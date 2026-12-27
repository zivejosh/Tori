//! Turn a scan into a list of moves. A pure function: it never looks at the disk.

use crate::custom::{FolderTrial, Trial};
use crate::model::{
    Collision, FileEntry, Fingerprint, Kind, Move, PlannedUnit, Reason, Root, Scan, Signal, Skip,
    SkipReason, Unit, UnitChoice, UnitOutcome,
};
use crate::names;
use crate::protect::Protected;
use crate::rules::{Facts, Rule, RuleSet, Template};
use crate::view::Excluded;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::fmt;
use std::marker::PhantomData;
use std::path::{Path, PathBuf};

/// Not yet agreed to. Can be looked at, not carried out.
#[derive(Debug, Clone)]
pub struct Draft;

/// Agreed to by the user. The only kind [`crate::Engine::execute`] takes.
#[derive(Debug)]
pub struct Approved;

/// What would move, and what would not.
///
/// The fields are private and there is no way to read a plan from text, so a
/// plan can only come from [`plan()`] and only [`Plan::approve`] can approve it.
#[derive(Debug, Clone)]
pub struct Plan<S = Draft> {
    preset: String,
    moves: Vec<Move>,
    skips: Vec<Skip>,
    units: Vec<PlannedUnit>,
    already_in_place: usize,
    id: PlanId,
    state: PhantomData<S>,
}

/// A digest of everything in a plan: the same ID means the same moves.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(into = "String", try_from = "String")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, type = "string"))]
pub struct PlanId([u8; 32]);

impl fmt::Display for PlanId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&blake3::Hash::from_bytes(self.0).to_hex())
    }
}

impl From<PlanId> for String {
    fn from(id: PlanId) -> String {
        id.to_string()
    }
}

impl TryFrom<String> for PlanId {
    type Error = String;
    fn try_from(text: String) -> Result<Self, String> {
        match blake3::Hash::from_hex(&text) {
            Ok(hash) => Ok(PlanId(*hash.as_bytes())),
            Err(e) => Err(format!("not a plan ID: {e}")),
        }
    }
}

/// The user's yes: to the plan they were shown, less what they unticked.
#[derive(Debug, Clone)]
pub struct ApprovalToken {
    seen: PlanId,
    excluded: Excluded,
}

impl ApprovalToken {
    pub fn new(seen: PlanId, excluded: Excluded) -> Self {
        ApprovalToken { seen, excluded }
    }
}

impl<S> Plan<S> {
    pub fn id(&self) -> PlanId {
        self.id
    }
    pub fn preset(&self) -> &str {
        &self.preset
    }
    pub fn moves(&self) -> &[Move] {
        &self.moves
    }
    pub fn skips(&self) -> &[Skip] {
        &self.skips
    }
    pub fn units(&self) -> &[PlannedUnit] {
        &self.units
    }
    pub fn already_in_place(&self) -> usize {
        self.already_in_place
    }
}

impl Plan<Draft> {
    /// Fails if the token is for any other plan than this one.
    pub fn approve(mut self, token: &ApprovalToken) -> crate::Result<Plan<Approved>> {
        if token.seen != self.id {
            return crate::error::invalid("this plan is out of date; scan again");
        }
        self.moves.retain(|m| token.excluded.allows(m));
        Ok(Plan {
            preset: self.preset,
            moves: self.moves,
            skips: self.skips,
            units: self.units,
            already_in_place: self.already_in_place,
            id: self.id,
            state: PhantomData,
        })
    }
}

impl Plan<Approved> {
    pub(crate) fn into_parts(self) -> (String, Vec<Move>, Vec<Skip>) {
        (self.preset, self.moves, self.skips)
    }
}

/// The time is part of it, so that every preview has an ID of its own.
fn digest(rules: &RuleSet, now_ns: i64, moves: &[Move], skips: &[Skip]) -> PlanId {
    fn part(hasher: &mut blake3::Hasher, bytes: &[u8]) {
        // The length keeps "ab" + "c" apart from "a" + "bc".
        hasher.update(&(bytes.len() as u64).to_le_bytes());
        hasher.update(bytes);
    }
    let mut h = blake3::Hasher::new();
    part(&mut h, rules.id.as_bytes());
    part(&mut h, &now_ns.to_le_bytes());
    for m in moves {
        part(&mut h, m.src.as_os_str().as_encoded_bytes());
        part(&mut h, m.dst.as_os_str().as_encoded_bytes());
        part(&mut h, &[u8::from(m.is_dir)]);
        part(&mut h, &m.fp.id.to_le_bytes());
        part(&mut h, &m.fp.size.to_le_bytes());
        part(&mut h, &m.fp.mtime_ns.to_le_bytes());
    }
    for s in skips {
        part(&mut h, s.path.as_os_str().as_encoded_bytes());
    }
    PlanId(*h.finalize().as_bytes())
}

pub struct PlanOptions {
    pub collision: Collision,
    /// Answers to "ask", by source path.
    pub answers: HashMap<PathBuf, Collision>,
    pub choices: HashMap<PathBuf, UnitChoice>,
    pub protected: Protected,
    /// Refuse paths other Windows programs could not open.
    pub limit_paths: bool,
    pub now_ns: i64,
}

/// Something that will move once it has a free name.
struct Candidate<'a> {
    src: &'a Path,
    name: &'a str,
    fp: Fingerprint,
    is_dir: bool,
    kind: Kind,
    rule: &'a str,
    reason: Reason,
    root: &'a Root,
    target: Target<'a>,
}

struct Target<'a> {
    base: &'a Root,
    parts: Vec<String>,
}

impl Target<'_> {
    fn dir(&self) -> PathBuf {
        self.parts
            .iter()
            .fold(self.base.path.clone(), |dir, part| dir.join(part))
    }
}

pub fn plan(scan: &Scan, rules: &RuleSet, opts: &PlanOptions) -> Plan {
    let mut skips = scan.skips.clone();
    let mut already_in_place = 0;
    let mut candidates = Vec::with_capacity(scan.files.len());

    for f in &scan.files {
        if !rules.only_kinds.is_empty() && !rules.only_kinds.contains(&f.kind) {
            skips.push(Skip {
                path: f.path.clone(),
                reason: SkipReason::NotThisPreset,
            });
            continue;
        }
        let root = &*f.root;
        let (rule, reason) = rules.decide(&facts(f, root, opts.now_ns));
        if rules.leave_rest && reason == Reason::CatchAll {
            skips.push(Skip {
                path: f.path.clone(),
                reason: SkipReason::NoMatch,
            });
            continue;
        }
        let Some(target) = resolve(scan, root, &rule.to, &rule.otherwise, f) else {
            skips.push(Skip {
                path: f.path.clone(),
                reason: SkipReason::BadName,
            });
            continue;
        };
        if f.path.parent() == Some(&target.dir()) {
            already_in_place += 1;
            continue;
        }
        candidates.push(Candidate {
            src: &f.path,
            name: &f.name,
            fp: f.fp,
            is_dir: false,
            kind: f.kind,
            rule: &rule.name,
            reason,
            root,
            target,
        });
    }

    let mut units = place_units(scan, rules, opts, &mut candidates);

    // A folder that something else is going into must not leave.
    let needed: HashSet<String> = candidates
        .iter()
        .flat_map(|c| {
            let dir = c.target.dir();
            let parts = c.target.parts.len();
            dir.ancestors().take(parts).map(dir_key).collect::<Vec<_>>()
        })
        .collect();
    let stays = |path: &Path| needed.contains(&dir_key(path));
    candidates.retain(|c| !c.is_dir || !stays(c.src));
    for u in &mut units {
        if matches!(u.outcome, UnitOutcome::Moves { .. }) && stays(&u.unit.path) {
            u.outcome = UnitOutcome::AlreadyThere;
        }
    }

    let moves = assign_names(scan, opts, candidates, &mut skips);
    // A unit can still be stopped by a name clash or an over-long path.
    let moving: HashSet<&Path> = moves.iter().filter(|m| m.is_dir).map(|m| &*m.src).collect();
    for u in &mut units {
        if matches!(u.outcome, UnitOutcome::Moves { .. }) && !moving.contains(&*u.unit.path) {
            let at = skips.iter().position(|s| s.path == u.unit.path);
            let reason = at.map_or(SkipReason::NameTaken, |i| skips.remove(i).reason);
            u.outcome = UnitOutcome::Blocked { reason };
        }
    }
    Plan {
        id: digest(rules, opts.now_ns, &moves, &skips),
        preset: rules.id.clone(),
        moves,
        skips,
        units,
        already_in_place,
        state: PhantomData,
    }
}

fn place_units<'a>(
    scan: &'a Scan,
    rules: &'a RuleSet,
    opts: &PlanOptions,
    candidates: &mut Vec<Candidate<'a>>,
) -> Vec<PlannedUnit> {
    let mut units = Vec::with_capacity(scan.units.len());
    for unit in &scan.units {
        let root = &*unit.root;
        let outcome = match place_unit(scan, rules, opts, unit, root) {
            Ok((target, rule, reason)) => {
                let to = label(target.base, &target.dir());
                candidates.push(Candidate {
                    src: &unit.path,
                    name: &unit.name,
                    fp: unit.fp,
                    is_dir: true,
                    kind: unit.contents.theme.unwrap_or(Kind::Other),
                    rule,
                    reason,
                    root,
                    target,
                });
                UnitOutcome::Moves { to }
            }
            Err(outcome) => outcome,
        };
        units.push(PlannedUnit {
            unit: unit.clone(),
            label: label(root, &unit.path),
            outcome,
        });
    }
    units
}

fn facts<'a>(f: &'a FileEntry, root: &Root, now_ns: i64) -> Facts<'a> {
    Facts {
        name: &f.name,
        ext: &f.ext,
        kind: f.kind,
        size: f.fp.size,
        came_from: root.place,
        taken: f.taken,
        age_days: now_ns.saturating_sub(f.added_ns) / 86_400_000_000_000,
    }
}

/// Count what each folder of a structure would get, and which folders want the
/// same files. Used while a structure is being made.
pub(crate) fn try_out(scan: &Scan, rules: &RuleSet, now_ns: i64) -> Trial {
    let mut trial = Trial {
        folders: vec![FolderTrial::default(); rules.folders.len()],
        rest: 0,
    };
    let mut taken_by: HashMap<(usize, usize), u64> = HashMap::new();
    for f in &scan.files {
        let facts = facts(f, &f.root, now_ns);
        let mut winner = None;
        let folders = rules.folders.iter().zip(&mut trial.folders).enumerate();
        for (i, (rule, folder)) in folders {
            if rule.matches(&facts).is_none() {
                continue;
            }
            if let Some(winner) = winner {
                folder.taken += 1;
                *taken_by.entry((i, winner)).or_default() += 1;
                continue;
            }
            winner = Some(i);
            folder.count += 1;
            if folder.samples.len() < 3 {
                folder.samples.push(f.name.clone());
            }
        }
        trial.rest += u64::from(winner.is_none());
    }
    for (i, folder) in trial.folders.iter_mut().enumerate() {
        let rivals = taken_by.iter().filter(|((loser, _), _)| *loser == i);
        folder.taken_by = rivals
            .max_by_key(|((_, w), n)| (**n, std::cmp::Reverse(*w)))
            .map(|((_, w), _)| *w);
    }
    trial
}

fn place_unit<'a>(
    scan: &'a Scan,
    rules: &'a RuleSet,
    opts: &PlanOptions,
    unit: &Unit,
    root: &'a Root,
) -> Result<(Target<'a>, &'a str, Reason), UnitOutcome> {
    let theme = unit.contents.theme;
    let fixed = |to: &Template, otherwise: &Template| {
        let base = pick_base(scan, root, to);
        let parts = if base.is_some() {
            &to.parts
        } else {
            &otherwise.parts
        };
        Target {
            base: base.unwrap_or(root),
            parts: parts.clone(),
        }
    };
    let (target, rule, reason) = match opts.choices.get(&unit.path) {
        Some(UnitChoice::MoveTo { to }) => {
            let to = Template::parse(to).map_err(|_unreadable| UnitOutcome::Stays)?;
            let inside = Template {
                place: None,
                parts: to.parts.clone(),
            };
            (fixed(&to, &inside), "", Reason::Unit { theme: None })
        }
        Some(UnitChoice::Leave) => return Err(UnitOutcome::Chosen),
        _ if unit.level <= 2 || matches!(unit.signal, Signal::SavedPage { .. }) => {
            return Err(UnitOutcome::Stays);
        }
        _ => {
            let rule: &Rule = theme
                .and_then(|kind| rules.for_unit(kind))
                .ok_or(UnitOutcome::Mixed)?;
            (
                fixed(&rule.to, &rule.otherwise),
                &*rule.name,
                Reason::Unit { theme },
            )
        }
    };
    let dir = target.dir();
    // Already there, or being asked to move into itself.
    if unit.path.parent() == Some(&dir) || dir.starts_with(&unit.path) || unit.path == root.path {
        return Err(UnitOutcome::AlreadyThere);
    }
    match &unit.contents.blocker {
        Some(reason) => Err(UnitOutcome::Blocked {
            reason: reason.clone(),
        }),
        None => Ok((target, rule, reason)),
    }
}

/// The folder being tidied that a template's place refers to, if moving there
/// stays on the same drive and within the same cloud folder.
fn pick_base<'a>(scan: &'a Scan, from: &Root, to: &Template) -> Option<&'a Root> {
    let place = to.place?;
    scan.roots
        .iter()
        .map(|r| &**r)
        .find(|r| r.place == Some(place) && r.dev == from.dev && r.sync_root == from.sync_root)
}

fn resolve<'a>(
    scan: &'a Scan,
    root: &'a Root,
    to: &Template,
    otherwise: &Template,
    f: &FileEntry,
) -> Option<Target<'a>> {
    match pick_base(scan, root, to) {
        Some(base) => Some(Target {
            base,
            parts: to.expand(f.taken, &f.ext)?,
        }),
        None => Some(Target {
            base: root,
            parts: otherwise.expand(f.taken, &f.ext)?,
        }),
    }
}

/// How a folder is shown to the user: "Documents/School", not a full path.
pub(crate) fn label(root: &Root, dir: &Path) -> String {
    let mut out = root.label.clone();
    for part in dir
        .strip_prefix(&root.path)
        .into_iter()
        .flat_map(Path::iter)
    {
        out.push('/');
        out.push_str(&part.to_string_lossy());
    }
    out
}

/// Folders compared the way a case-insensitive disk would.
fn dir_key(dir: &Path) -> String {
    // Rebuilt from its parts, so that a trailing slash makes no difference.
    names::key(&dir.components().collect::<PathBuf>().to_string_lossy())
}

fn assign_names(
    scan: &Scan,
    opts: &PlanOptions,
    candidates: Vec<Candidate<'_>>,
    skips: &mut Vec<Skip>,
) -> Vec<Move> {
    // Names that are, or will be, used in each folder. A name whose file is
    // about to leave still counts, so no move depends on another.
    let mut taken: HashMap<String, HashSet<String>> = HashMap::new();
    for (dir, names) in &scan.occupied {
        taken
            .entry(dir_key(dir))
            .or_default()
            .extend(names.iter().cloned());
    }
    // Folders that will be created come first, so no file takes their name.
    for c in &candidates {
        let mut dir = c.target.base.path.clone();
        for part in &c.target.parts {
            taken
                .entry(dir_key(&dir))
                .or_default()
                .insert(names::key(part));
            dir.push(part);
        }
    }

    // Files sitting where a folder is needed.
    let in_the_way: HashSet<String> = scan
        .files
        .iter()
        .map(|f| &f.path)
        .chain(scan.skips.iter().map(|s| &s.path))
        .map(|p| dir_key(p))
        .collect();

    let mut moves = Vec::with_capacity(candidates.len());
    for (next_id, c) in (0..).zip(candidates) {
        let dir = c.target.dir();
        let folders = dir.ancestors().take(c.target.parts.len());
        if folders
            .into_iter()
            .any(|d| in_the_way.contains(&dir_key(d)))
        {
            skips.push(Skip {
                path: c.src.into(),
                reason: SkipReason::BlockedDestination,
            });
            continue;
        }
        let used = taken.entry(dir_key(&dir)).or_default();
        let choice = opts.answers.get(c.src).copied().unwrap_or(opts.collision);
        let mut name = c.name.to_owned();
        let renamed = used.contains(&names::key(&name));
        let problem = match (renamed, choice) {
            (true, Collision::Skip) => Some(SkipReason::NameTaken),
            (true, Collision::Ask) => Some(SkipReason::NeedsChoice),
            _ => None,
        };
        if renamed {
            let mut free = (2..).map(|n| names::with_suffix(c.name, n, c.is_dir));
            name = free
                .find(|n| !used.contains(&names::key(n)))
                .unwrap_or(name);
        }
        let dst = dir.join(&name);
        let problem = problem.or_else(|| {
            if names::check_length(&name).is_err()
                || opts.limit_paths && dst.to_string_lossy().encode_utf16().count() >= 260
            {
                Some(SkipReason::PathTooLong)
            } else if opts.protected.is_system(&dst) {
                Some(SkipReason::Protected)
            } else if opts.protected.is_user(&dst) {
                Some(SkipReason::UserProtected)
            } else {
                None
            }
        });
        if let Some(reason) = problem {
            skips.push(Skip {
                path: c.src.into(),
                reason,
            });
            continue;
        }
        used.insert(names::key(&name));
        moves.push(Move {
            id: next_id,
            dev: c.root.dev,
            src: c.src.into(),
            base: c.target.base.path.clone(),
            is_dir: c.is_dir,
            fp: c.fp,
            kind: c.kind,
            reason: c.reason,
            rule: c.rule.into(),
            from: label(c.root, c.src.parent().unwrap_or(c.src)),
            to: label(c.target.base, &dir),
            dst,
            renamed,
        });
    }
    moves
}

#[cfg(test)]
mod tests;
