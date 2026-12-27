//! A plan as the user sees it: counts and samples, not 50,000 rows.

use crate::model::{Move, Reason, Signal, SkipReason, UnitOutcome};
use crate::plan::{Plan, PlanId};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct PlanView {
    pub id: PlanId,
    pub preset: String,
    pub total: usize,
    pub renamed: usize,
    pub already_in_place: usize,
    pub groups: Vec<Group>,
    pub sources: Vec<Source>,
    /// How many go from each source to each group, so that totals stay right
    /// when either end is unticked.
    pub flows: Vec<Flow>,
    pub units: Vec<UnitView>,
    pub skips: Vec<SkipGroup>,
}

/// Everything one rule sends to one folder.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct Group {
    pub to: String,
    pub rule: String,
    pub count: usize,
    pub bytes: u64,
    pub samples: Vec<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct Source {
    pub label: String,
    pub count: usize,
}

#[derive(Debug, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct Flow {
    pub from: String,
    pub to: String,
    pub rule: String,
    pub count: usize,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct UnitView {
    pub path: String,
    pub label: String,
    pub name: String,
    pub level: u8,
    pub signal: Signal,
    pub outcome: UnitOutcome,
    pub files: u64,
    pub inside: Vec<String>,
    /// Its move, if it has one, for unticking.
    pub move_id: Option<u32>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct SkipGroup {
    pub reason: SkipReason,
    pub count: usize,
    pub samples: Vec<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct Row {
    /// Set for moves, not for skipped files.
    pub id: Option<u32>,
    pub path: String,
    pub name: String,
    pub new_name: Option<String>,
    pub from: String,
    pub to: String,
    pub rule: String,
    pub reason: Option<Reason>,
}

/// Which rows of a plan to list.
#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "by", rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub enum Filter {
    Group { to: String, rule: String },
    Source { label: String },
    Skip { reason: SkipReason },
    All,
}

/// What the user unticked.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct Excluded {
    pub groups: HashSet<(String, String)>,
    pub sources: HashSet<String>,
    pub moves: HashSet<u32>,
}

impl Excluded {
    pub(crate) fn allows(&self, m: &Move) -> bool {
        !self.moves.contains(&m.id)
            && !self.sources.contains(&m.from)
            && !self.groups.contains(&(m.to.clone(), m.rule.clone()))
    }
}

#[derive(Debug, Clone, Copy, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub enum Sort {
    #[default]
    Name,
    From,
    To,
}

const SAMPLES: usize = 5;

fn file_name(path: &std::path::Path) -> String {
    path.file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned()
}

impl PlanView {
    pub fn new(plan: &Plan) -> Self {
        let mut groups: BTreeMap<(&str, &str), Group> = BTreeMap::new();
        let mut sources: BTreeMap<&str, usize> = BTreeMap::new();
        let mut flows: BTreeMap<(&str, &str, &str), usize> = BTreeMap::new();
        let mut unit_moves: HashMap<&std::path::Path, u32> = HashMap::new();
        for m in plan.moves() {
            let group = groups.entry((&m.to, &m.rule)).or_insert_with(|| Group {
                to: m.to.clone(),
                rule: m.rule.clone(),
                count: 0,
                bytes: 0,
                samples: vec![],
            });
            group.count += 1;
            if m.is_dir {
                unit_moves.insert(&m.src, m.id);
            } else {
                group.bytes += m.fp.size;
            }
            if group.samples.len() < SAMPLES {
                group.samples.push(file_name(&m.src));
            }
            *sources.entry(&m.from).or_default() += 1;
            *flows.entry((&m.from, &m.to, &m.rule)).or_default() += 1;
        }
        let mut skips: HashMap<&SkipReason, SkipGroup> = HashMap::new();
        for s in plan.skips() {
            let group = skips.entry(&s.reason).or_insert_with(|| SkipGroup {
                reason: s.reason.clone(),
                count: 0,
                samples: vec![],
            });
            group.count += 1;
            if group.samples.len() < SAMPLES {
                group.samples.push(file_name(&s.path));
            }
        }
        let mut skips: Vec<_> = skips.into_values().collect();
        skips.sort_by_key(|s| (std::cmp::Reverse(s.count), s.reason.to_string()));
        PlanView {
            id: plan.id(),
            preset: plan.preset().into(),
            total: plan.moves().len(),
            renamed: plan.moves().iter().filter(|m| m.renamed).count(),
            already_in_place: plan.already_in_place(),
            groups: groups.into_values().collect(),
            sources: sources
                .into_iter()
                .map(|(label, count)| Source {
                    label: label.into(),
                    count,
                })
                .collect(),
            flows: flows
                .into_iter()
                .map(|((from, to, rule), count)| Flow {
                    from: from.into(),
                    to: to.into(),
                    rule: rule.into(),
                    count,
                })
                .collect(),
            units: plan
                .units()
                .iter()
                .map(|u| UnitView {
                    path: u.unit.path.to_string_lossy().into_owned(),
                    label: u.label.clone(),
                    name: u.unit.name.clone(),
                    level: u.unit.level,
                    signal: u.unit.signal.clone(),
                    outcome: u.outcome.clone(),
                    files: u.unit.contents.files,
                    inside: u.unit.contents.sample.clone(),
                    move_id: unit_moves.get(&*u.unit.path).copied(),
                })
                .collect(),
            skips,
        }
    }
}

pub fn rows(plan: &Plan, filter: &Filter, sort: Sort, offset: usize, limit: usize) -> Vec<Row> {
    if let Filter::Skip { reason } = filter {
        return plan
            .skips()
            .iter()
            .filter(|s| s.reason == *reason)
            .skip(offset)
            .take(limit)
            .map(|s| Row {
                id: None,
                path: s.path.to_string_lossy().into_owned(),
                name: file_name(&s.path),
                new_name: None,
                from: s.path.parent().map_or_else(String::new, file_name),
                to: String::new(),
                rule: String::new(),
                reason: None,
            })
            .collect();
    }
    let mut moves: Vec<&Move> = plan
        .moves()
        .iter()
        .filter(|m| match filter {
            Filter::Group { to, rule } => m.to == *to && m.rule == *rule,
            Filter::Source { label } => m.from == *label,
            _ => true,
        })
        .collect();
    moves.sort_by_cached_key(|m| {
        let folder = match sort {
            Sort::Name => String::new(),
            Sort::From => m.from.clone(),
            Sort::To => m.to.clone(),
        };
        (folder, crate::names::key(&file_name(&m.src)))
    });
    moves
        .into_iter()
        .skip(offset)
        .take(limit)
        .map(|m| Row {
            id: Some(m.id),
            path: m.src.to_string_lossy().into_owned(),
            name: file_name(&m.src),
            new_name: m.renamed.then(|| file_name(&m.dst)),
            from: m.from.clone(),
            to: m.to.clone(),
            rule: m.rule.clone(),
            reason: Some(m.reason.clone()),
        })
        .collect()
}
