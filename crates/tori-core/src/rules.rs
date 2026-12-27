//! Structures: which file goes in which folder. First matching rule wins, and
//! every structure ends in an Unsorted folder.

use crate::error::{Result, invalid};
use crate::model::{Kind, Place, Reason};
use crate::names;
use jiff::civil::Date;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// A destination such as `{pictures}/{year}/{year}-{month}`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Template {
    /// The user folder it starts in. `None` means the folder being tidied.
    pub place: Option<Place>,
    pub parts: Vec<String>,
}

const TOKENS: [&str; 3] = ["{year}", "{month}", "{ext}"];

impl Template {
    pub fn parse(text: &str) -> Result<Self> {
        let mut parts: Vec<&str> = text.split('/').collect();
        let named = |part: &str| {
            Place::ALL
                .into_iter()
                .find(|p| part == format!("{{{}}}", p.token()))
        };
        let place = parts.first().and_then(|first| named(first));
        if place.is_some() {
            parts.remove(0);
        }
        for part in &parts {
            // Tokens become digits or a short word, so check what is around them.
            let sample = TOKENS
                .iter()
                .fold(part.to_string(), |s, t| s.replace(t, "0"));
            if let Err(problem) = names::check_portable(&sample) {
                return invalid(format!("\"{text}\": {problem}"));
            }
            if sample.contains(['{', '}']) {
                return invalid(format!("\"{text}\": unknown token in \"{part}\""));
            }
        }
        Ok(Template {
            place,
            parts: parts.into_iter().map(str::to_owned).collect(),
        })
    }

    pub fn uses_date(&self) -> bool {
        self.parts
            .iter()
            .any(|p| p.contains("{year}") || p.contains("{month}"))
    }

    pub(crate) fn is_fixed(&self) -> bool {
        !self.parts.iter().any(|p| p.contains('{'))
    }

    /// Fill in the tokens. `None` if a date is needed and there is none.
    pub fn expand(&self, taken: Option<Date>, ext: &str) -> Option<Vec<String>> {
        if self.uses_date() && taken.is_none() {
            return None;
        }
        let year = taken.map_or_else(String::new, |d| d.year().to_string());
        let month = taken.map_or_else(String::new, |d| format!("{:02}", d.month()));
        let ext = if names::check_portable(ext).is_ok() {
            ext
        } else {
            "no extension"
        };
        let fill = |p: &String| {
            p.replace("{year}", &year)
                .replace("{month}", &month)
                .replace("{ext}", ext)
        };
        Some(self.parts.iter().map(fill).collect())
    }

    /// Whether `folder` is one this template would create on the way to a file.
    pub fn leads_through(&self, folder: &[&str]) -> bool {
        folder.len() <= self.parts.len()
            && folder
                .iter()
                .zip(&self.parts)
                .all(|(name, part)| part_matches(part, name))
    }
}

fn part_matches(part: &str, name: &str) -> bool {
    let digits = |n: usize| {
        let (start, rest) = name.split_at_checked(n)?;
        start.bytes().all(|b| b.is_ascii_digit()).then_some(rest)
    };
    if let Some(rest) = part.strip_prefix("{year}") {
        return digits(4).is_some_and(|name| part_matches(rest, name));
    }
    if let Some(rest) = part.strip_prefix("{month}") {
        return digits(2).is_some_and(|name| part_matches(rest, name));
    }
    if let Some(rest) = part.strip_prefix("{ext}") {
        let ends = name
            .char_indices()
            .skip(1)
            .map(|(i, _)| i)
            .chain([name.len()]);
        let mut left = ends.filter_map(|i| name.get(i..));
        return left.any(|name| part_matches(rest, name));
    }
    let (mut part, mut name) = (part.chars(), name.chars());
    match (part.next(), name.next()) {
        (None, None) => true,
        (Some(p), Some(n)) => {
            names::key(&p.to_string()) == names::key(&n.to_string())
                && part_matches(part.as_str(), name.as_str())
        }
        _ => false,
    }
}

/// What a file must be to match. Every condition given must hold; within a
/// list, any one entry is enough.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct When {
    pub kind: Vec<Kind>,
    pub extension: Vec<String>,
    pub name_contains: Vec<String>,
    pub came_from: Vec<Place>,
    pub taken_in: Vec<i16>,
    pub has_date: Option<bool>,
    pub bigger_than_mb: Option<u64>,
    pub older_than_days: Option<u32>,
}

/// One destination folder.
#[derive(Debug, Clone)]
pub struct Rule {
    pub name: String,
    /// Where files go when the place is being tidied too.
    pub to: Template,
    /// Where they go otherwise, inside the folder they are already in.
    pub otherwise: Template,
    pub when: When,
}

#[derive(Debug, Clone)]
pub struct RuleSet {
    pub id: String,
    pub name: String,
    pub description: String,
    /// Only tidies these places. Empty means all.
    pub applies_to: Vec<Place>,
    /// Leaves every other kind alone. Empty means all.
    pub only_kinds: Vec<Kind>,
    /// In order: the first that matches wins.
    pub folders: Vec<Rule>,
    /// Takes whatever no folder matches.
    pub unsorted: Rule,
    /// Leave files only Unsorted matches where they are.
    pub leave_rest: bool,
    pub(crate) units: HashMap<Kind, String>,
}

pub const UNSORTED: &str = "Unsorted";

/// What a rule can look at.
#[derive(Debug, Clone, Copy)]
pub struct Facts<'a> {
    pub name: &'a str,
    pub ext: &'a str,
    pub kind: Kind,
    pub size: u64,
    pub came_from: Option<Place>,
    pub taken: Option<Date>,
    pub age_days: i64,
}

impl RuleSet {
    /// Read a structure from a preset file. See docs/preset-format.md.
    pub fn parse(text: &str) -> Result<Self> {
        crate::preset::parse(text)
    }

    /// Build from checked parts. Adds the Unsorted folder.
    pub(crate) fn custom(
        id: String,
        name: String,
        folders: Vec<Rule>,
        units: HashMap<Kind, String>,
        leave_rest: bool,
    ) -> RuleSet {
        let unsorted = |place| Template {
            place,
            parts: vec![UNSORTED.into()],
        };
        RuleSet {
            id,
            name,
            description: String::new(),
            applies_to: vec![],
            only_kinds: vec![],
            folders,
            unsorted: Rule {
                name: UNSORTED.into(),
                to: unsorted(Some(Place::Downloads)),
                otherwise: unsorted(None),
                when: When::default(),
            },
            leave_rest,
            units,
        }
    }

    /// Every folder, with Unsorted last.
    pub fn all_folders(&self) -> impl Iterator<Item = &Rule> {
        self.folders.iter().chain([&self.unsorted])
    }

    /// Send everything one rule matches somewhere else.
    pub fn redirect(&mut self, rule: &str, to: &str) -> Result<()> {
        let to = Template::parse(to)?;
        let mut all = self.folders.iter_mut().chain([&mut self.unsorted]);
        let Some(rule) = all.find(|r| r.name == rule) else {
            return invalid(format!("there is no folder called \"{rule}\""));
        };
        if !to.is_fixed() {
            return invalid("pick a folder without tokens");
        }
        rule.otherwise = Template {
            place: None,
            parts: to.parts.clone(),
        };
        rule.to = to;
        Ok(())
    }

    pub fn needs_dates(&self) -> bool {
        self.folders
            .iter()
            .any(|r| r.when.has_date.is_some() || !r.when.taken_in.is_empty())
    }

    /// The first rule that matches, and why.
    pub fn decide(&self, facts: &Facts<'_>) -> (&Rule, Reason) {
        self.folders
            .iter()
            .find_map(|rule| rule.matches(facts).map(|reason| (rule, reason)))
            .unwrap_or((&self.unsorted, Reason::CatchAll))
    }

    /// Where a whole folder of one kind of file goes.
    pub fn for_unit(&self, theme: Kind) -> Option<&Rule> {
        let name = self.units.get(&theme)?;
        self.all_folders().find(|r| r.name == *name)
    }
}

impl Rule {
    pub fn matches(&self, f: &Facts<'_>) -> Option<Reason> {
        let w = &self.when;
        let word = w
            .name_contains
            .iter()
            .find(|word| names::key(f.name).contains(&names::key(word)));
        let fits = (w.kind.is_empty() || w.kind.contains(&f.kind))
            && (w.extension.is_empty()
                || w.extension.iter().any(|e| e.eq_ignore_ascii_case(f.ext)))
            && (w.name_contains.is_empty() || word.is_some())
            && (w.came_from.is_empty() || f.came_from.is_some_and(|p| w.came_from.contains(&p)))
            && (w.taken_in.is_empty() || f.taken.is_some_and(|d| w.taken_in.contains(&d.year())))
            && w.has_date.is_none_or(|wanted| wanted == f.taken.is_some())
            && w.bigger_than_mb
                .is_none_or(|mb| f.size > mb.saturating_mul(1_000_000))
            && w.older_than_days
                .is_none_or(|days| f.age_days > i64::from(days));
        if !fits {
            return None;
        }
        let ext = f.ext.to_owned();
        // Say the most specific thing that is true.
        Some(if let Some(word) = word {
            Reason::NameContains {
                kind: f.kind,
                ext,
                word: word.clone(),
            }
        } else if let (Some(d), true) = (f.taken, w.has_date.is_some() || !w.taken_in.is_empty()) {
            Reason::Taken {
                year: d.year(),
                month: d.month(),
            }
        } else if self.name == "No date" && f.taken.is_none() {
            Reason::NoDate
        } else if let Some(days) = w.older_than_days {
            Reason::Older { days }
        } else if let Some(mb) = w.bigger_than_mb {
            Reason::Bigger {
                bytes: mb.saturating_mul(1_000_000),
            }
        } else if !w.kind.is_empty() || !w.extension.is_empty() {
            Reason::Type { kind: f.kind, ext }
        } else if let Some(place) = f.came_from.filter(|_| !w.came_from.is_empty()) {
            Reason::CameFrom { place }
        } else {
            Reason::CatchAll
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn facts(name: &str, kind: Kind) -> Facts<'_> {
        Facts {
            name,
            ext: "x",
            kind,
            size: 1,
            came_from: None,
            taken: None,
            age_days: 0,
        }
    }

    #[test]
    fn presets_parse_and_always_have_an_answer() {
        let presets = crate::preset::built_in().unwrap();
        assert_eq!(presets.len(), 3);
        assert_eq!(presets[0].id, "simple-by-type");
        for p in presets {
            assert_eq!(p.decide(&facts("??", Kind::Unknown)).0.name, UNSORTED);
        }
    }

    #[test]
    fn first_match_wins() {
        let downloads = crate::preset::built_in().unwrap().remove(1);
        let old = |kind| Facts {
            age_days: 400,
            ..facts("a", kind)
        };
        assert_eq!(downloads.decide(&old(Kind::Document)).0.name, "Documents");
        assert_eq!(
            downloads.decide(&old(Kind::Video)).0.name,
            "Older than 30 days - review"
        );
        assert_eq!(downloads.decide(&facts("a", Kind::Video)).0.name, UNSORTED);
    }

    #[test]
    fn templates() {
        let t = Template::parse("{pictures}/{year}/{year}-{month}").unwrap();
        let date = Date::new(2026, 3, 9).ok();
        assert_eq!(t.expand(date, "").unwrap(), ["2026", "2026-03"]);
        assert_eq!(t.expand(None, ""), None);
        assert!(t.leads_through(&["2026"]) && t.leads_through(&["2025", "2025-12"]));
        assert!(!t.leads_through(&["Japan"]) && !t.leads_through(&["2026", "2026-03", "x"]));
        for bad in [
            "/etc",
            "a/../b",
            "{nope}/x",
            "CON",
            "a//b",
            "{downloads}/",
            "x/{oops}",
            "",
        ] {
            assert!(Template::parse(bad).is_err(), "{bad:?}");
        }
    }
}
