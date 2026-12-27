//! Structures people make themselves, in the shape the editor works with.
//! Before use each becomes an ordinary [`RuleSet`], so the engine treats it
//! exactly like a built-in one.

use crate::error::{Result, invalid};
use crate::model::{Kind, Place};
use crate::rules::{Rule, RuleSet, Template, When};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct Structure {
    /// Empty until it is first saved.
    #[serde(default)]
    pub id: String,
    pub name: String,
    /// In order: a file goes to the first folder that fits it.
    pub folders: Vec<Folder>,
    /// Leave files that fit nothing where they are, rather than in Unsorted.
    pub leave_rest: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct Folder {
    pub place: Place,
    /// Folder inside the place, such as `School/Biology`. Empty for its top.
    pub path: String,
    #[serde(default)]
    pub split: Split,
    pub when: When,
}

/// Subfolders made as files arrive.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub enum Split {
    #[default]
    None,
    Year,
    Month,
    Type,
}

impl Split {
    fn parts(self) -> &'static [&'static str] {
        match self {
            Split::None => &[],
            Split::Year => &["{year}"],
            Split::Month => &["{year}", "{year}-{month}"],
            Split::Type => &["{ext}"],
        }
    }
}

const LONGEST_NAME: usize = 60;
const MOST_FOLDERS: usize = 100;

impl Structure {
    pub fn to_rules(&self) -> Result<RuleSet> {
        let name = self.name.trim();
        if name.is_empty() || name.chars().count() > LONGEST_NAME {
            return invalid("give your structure a name of up to 60 letters");
        }
        if self.folders.is_empty() || self.folders.len() > MOST_FOLDERS {
            return invalid("add between 1 and 100 folders");
        }
        let rules = self
            .folders
            .iter()
            .enumerate()
            .map(|(i, folder)| folder.to_rule(i + 1))
            .collect::<Result<Vec<_>>>()?;
        // A whole folder of pictures goes where any picture would go.
        let mut units = HashMap::new();
        for kind in [Kind::Document, Kind::Image, Kind::Video, Kind::Audio] {
            let mut both = self.folders.iter().zip(&rules);
            if let Some((_, rule)) = both.find(|(f, _)| f.takes_every(kind)) {
                units.insert(kind, rule.name.clone());
            }
        }
        Ok(RuleSet::custom(
            self.id.clone(),
            name.into(),
            rules,
            units,
            self.leave_rest,
        ))
    }

    /// A copy of a structure to change.
    pub fn copy_of(rules: &RuleSet) -> Structure {
        let folders = rules
            .folders
            .iter()
            .filter_map(|rule| {
                let place = rule.to.place?;
                let mut when = rule.when.clone();
                // Splitting by date asks for a date by itself.
                when.has_date = None;
                if !rules.applies_to.is_empty() {
                    when.came_from.clone_from(&rules.applies_to);
                }
                let split = [Split::Month, Split::Year, Split::Type]
                    .into_iter()
                    .find(|s| rule.to.parts.ends_with(&owned(s.parts())))
                    .unwrap_or_default();
                let fixed = rule.to.parts.len() - split.parts().len();
                let path: Vec<&str> = rule.to.parts.iter().take(fixed).map(|p| &**p).collect();
                let path = path.join("/");
                Some(Folder {
                    place,
                    path,
                    split,
                    when,
                })
            })
            .collect();
        Structure {
            id: String::new(),
            name: rules.name.clone(),
            folders,
            leave_rest: rules.leave_rest
                || !rules.applies_to.is_empty()
                || !rules.only_kinds.is_empty(),
        }
    }
}

fn owned(parts: &[&str]) -> Vec<String> {
    parts.iter().map(|s| (*s).to_owned()).collect()
}

impl Folder {
    fn to_rule(&self, number: usize) -> Result<Rule> {
        let mut when = self.when.clone();
        let given = |list: &mut Vec<String>| {
            for text in list.iter_mut() {
                *text = text.trim().trim_start_matches('.').to_owned();
            }
            list.retain(|text| !text.is_empty());
        };
        given(&mut when.extension);
        for word in &mut when.name_contains {
            *word = word.trim().to_owned();
        }
        when.name_contains.retain(|word| !word.is_empty());
        if when == When::default() {
            return invalid(format!("folder {number}: say what goes in it"));
        }

        let mut parts: Vec<String> = Vec::new();
        if !self.path.trim().is_empty() {
            parts.extend(self.path.split('/').map(|p| p.trim().to_owned()));
        }
        if parts.iter().any(|p| p.contains(['{', '}'])) {
            return invalid(format!("folder {number}: a name cannot contain {{ or }}"));
        }
        parts.extend(owned(self.split.parts()));
        if matches!(self.split, Split::Year | Split::Month) {
            when.has_date = Some(true);
        }
        let inside = |parts: &[String]| {
            Template::parse(&parts.join("/"))
                .map_err(|e| crate::Error::Invalid(format!("folder {number}: {e}")))
        };
        // If the place is not being tidied, use the same folder where the file is.
        let mut otherwise = parts.clone();
        if self.path.trim().is_empty() {
            otherwise.insert(0, self.place.folder_name().to_owned());
        }
        let otherwise = inside(&otherwise)?;
        Ok(Rule {
            // Two folders may share a destination, so the number tells them apart.
            name: number.to_string(),
            to: Template {
                place: Some(self.place),
                parts,
            },
            otherwise,
            when,
        })
    }

    /// Takes all files of a kind, with no other condition.
    fn takes_every(&self, kind: Kind) -> bool {
        self.split == Split::None
            && self.when.kind.contains(&kind)
            && self.when
                == When {
                    kind: self.when.kind.clone(),
                    ..When::default()
                }
    }
}

/// What a structure would do with the files there now.
#[derive(Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct Trial {
    pub folders: Vec<FolderTrial>,
    /// Files that fit no folder.
    pub rest: u64,
}

#[derive(Debug, Default, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct FolderTrial {
    pub count: u64,
    pub samples: Vec<String>,
    /// Files that fit this folder but go to an earlier one.
    pub taken: u64,
    /// Which earlier folder takes the most of them, counted from 0.
    pub taken_by: Option<usize>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rules::Facts;

    fn folder(path: &str, when: When) -> Folder {
        Folder {
            place: Place::Documents,
            path: path.into(),
            split: Split::None,
            when,
        }
    }

    fn structure(folders: Vec<Folder>) -> Structure {
        Structure {
            id: "x".into(),
            name: "Mine".into(),
            folders,
            leave_rest: true,
        }
    }

    fn words(word: &str) -> When {
        When {
            name_contains: vec![word.into()],
            ..When::default()
        }
    }

    #[test]
    fn the_first_folder_that_fits_wins() {
        let kinds = When {
            kind: vec![Kind::Document],
            ..When::default()
        };
        let rules = structure(vec![
            folder("School/Biology", words("bio")),
            folder("", kinds),
        ])
        .to_rules()
        .unwrap();
        let facts = |name| Facts {
            name,
            ext: "pdf",
            kind: Kind::Document,
            size: 1,
            came_from: None,
            taken: None,
            age_days: 0,
        };
        assert_eq!(
            rules.decide(&facts("BIO notes.pdf")).0.to.parts,
            ["School", "Biology"]
        );
        assert_eq!(rules.decide(&facts("letter.pdf")).0.name, "2");
        assert_eq!(rules.for_unit(Kind::Document).unwrap().name, "2");
        assert_eq!(rules.folders[1].otherwise.parts, ["Documents"]);
    }

    #[test]
    fn mistakes_are_refused_with_the_folder_number() {
        let error = |s: Structure| s.to_rules().unwrap_err().to_string();
        assert!(error(structure(vec![])).contains("add between"));
        let empty = structure(vec![folder("A", words("a")), folder("B", words("  "))]);
        assert_eq!(error(empty), "folder 2: say what goes in it");
        for bad in ["a//b", "CON", "a:b", "../x", "{year}", "x.", "/etc"] {
            let e = error(structure(vec![folder(bad, words("a"))]));
            assert!(e.starts_with("folder 1:"), "{bad}: {e}");
        }
        let unnamed = Structure {
            name: " ".into(),
            ..structure(vec![folder("A", words("a"))])
        };
        assert!(error(unnamed).contains("name"));
    }

    #[test]
    fn every_preset_can_be_copied_and_still_works() {
        for preset in crate::preset::built_in().unwrap() {
            let copy = Structure::copy_of(&preset);
            assert_eq!(copy.folders.len(), preset.folders.len());
            let rules = copy.to_rules().unwrap();
            for (a, b) in rules.folders.iter().zip(&preset.folders) {
                assert_eq!(a.to, b.to);
            }
        }
        let photos = Structure::copy_of(&crate::preset::built_in().unwrap()[2]);
        assert_eq!(photos.folders[0].split, Split::Month);
        assert!(photos.leave_rest);
    }
}
