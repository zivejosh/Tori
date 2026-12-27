//! The file format for structures, described in docs/preset-format.md.
//!
//! Every version that was ever released stays readable: a file is read as the
//! version it says it is, then turned into the newest form.

use crate::error::{Result, invalid};
use crate::model::{Kind, Place};
use crate::rules::{Rule, RuleSet, Template, UNSORTED, When};
use serde::Deserialize;
use std::collections::HashMap;

/// The first thing read, so the rest can be read the right way.
#[derive(Deserialize)]
struct Version {
    schema_version: u32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PresetV1 {
    #[serde(rename = "schema_version")]
    _schema_version: u32,
    id: String,
    name: String,
    description: String,
    #[serde(default)]
    applies_to: Vec<Place>,
    #[serde(default)]
    only_kinds: Vec<Kind>,
    folder: Vec<FolderV1>,
    unsorted: UnsortedV1,
    #[serde(default)]
    units: HashMap<Kind, String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FolderV1 {
    name: String,
    to: String,
    otherwise: String,
    when: When,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct UnsortedV1 {
    to: String,
    otherwise: String,
}

pub(crate) fn parse(text: &str) -> Result<RuleSet> {
    let Version { schema_version } = read(text)?;
    match schema_version {
        1 => read::<PresetV1>(text)?.into_rules(),
        0 => invalid("this is not a Tori structure: its version is 0"),
        _ => invalid("this structure was made with a newer version of Tori"),
    }
}

fn read<T: serde::de::DeserializeOwned>(text: &str) -> Result<T> {
    toml::from_str(text).or_else(|e| {
        let why = e.message();
        invalid(format!("this is not a Tori structure: {why}"))
    })
}

/// The structures that come with Tori.
pub(crate) fn built_in() -> Result<Vec<RuleSet>> {
    [
        include_str!("../presets/simple-by-type.toml"),
        include_str!("../presets/downloads-cleanup.toml"),
        include_str!("../presets/photos-by-date.toml"),
    ]
    .into_iter()
    .map(parse)
    .collect()
}

impl PresetV1 {
    fn into_rules(self) -> Result<RuleSet> {
        let mut folders: Vec<Rule> = Vec::with_capacity(self.folder.len());
        for f in self.folder {
            let rule = Rule {
                to: Template::parse(&f.to)?,
                otherwise: Template::parse(&f.otherwise)?,
                name: f.name,
                when: f.when,
            };
            if folders.iter().any(|other| other.name == rule.name) || rule.name == UNSORTED {
                return invalid(format!("there are two folders called \"{}\"", rule.name));
            }
            let dated = rule.when.has_date == Some(true) || !rule.when.taken_in.is_empty();
            if (rule.to.uses_date() || rule.otherwise.uses_date()) && !dated {
                return invalid(format!(
                    "\"{}\" uses a date, so it needs has_date",
                    rule.name
                ));
            }
            folders.push(rule);
        }
        let unsorted = Rule {
            name: UNSORTED.into(),
            to: Template::parse(&self.unsorted.to)?,
            otherwise: Template::parse(&self.unsorted.otherwise)?,
            when: When::default(),
        };
        if !unsorted.to.is_fixed() || !unsorted.otherwise.is_fixed() {
            return invalid("the Unsorted folder cannot use tokens");
        }
        let rules = RuleSet {
            id: self.id,
            name: self.name,
            description: self.description,
            applies_to: self.applies_to,
            only_kinds: self.only_kinds,
            folders,
            unsorted,
            leave_rest: false,
            units: self.units,
        };
        for target in rules.units.values() {
            match rules.all_folders().find(|r| r.name == *target) {
                Some(r) if r.to.is_fixed() && r.otherwise.is_fixed() => {}
                _ => return invalid(format!("whole folders cannot go to \"{target}\"")),
            }
        }
        Ok(rules)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_of_every_version_still_opens() {
        let v1 = parse(include_str!("../tests/fixtures/preset-v1.toml")).unwrap();
        assert_eq!(v1.id, "every-field");
        assert_eq!(v1.folders.len(), 2);
        assert_eq!(v1.folders[0].when.bigger_than_mb, Some(5));
        assert_eq!(v1.for_unit(Kind::Document).unwrap().name, "School");
    }

    #[test]
    fn the_example_in_the_guide_works() {
        let guide = include_str!("../../../docs/preset-format.md").replace("\r\n", "\n");
        let example = guide.split("```toml\n").nth(1).unwrap();
        let rules = parse(example.split("```").next().unwrap()).unwrap();
        assert_eq!(rules.id, "school");
        assert_eq!(rules.for_unit(Kind::Document).unwrap().name, "Biology");
    }

    #[test]
    fn bad_structures_are_refused() {
        let good = include_str!("../presets/simple-by-type.toml");
        let refused = |from: &str, to: &str| {
            assert!(good.contains(from), "{from:?} is not in the preset");
            parse(&good.replace(from, to)).unwrap_err().to_string()
        };
        assert!(refused("schema_version = 1", "schema_version = 2").contains("newer version"));
        refused("schema_version = 1", "");
        refused("schema_version = 1", "schema_version = 1\nsurprise = true");
        refused("name = \"Videos\"", "name = \"Images\"");
        refused("\"Images\"\nvideo", "\"Nope\"\nvideo");
        refused("{videos}", "{videos}/{year}");
    }
}
