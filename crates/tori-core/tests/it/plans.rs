//! What Tori would do with the awkward tree, written out in full. A change here
//! is a change in where people's files go, so read it before accepting it:
//!
//!   cargo insta review

use crate::common::Lab;
use std::path::Path;
use std::sync::Arc;
use tori_core::PlanView;

#[test]
fn every_structure_on_the_awkward_tree() {
    for preset in ["simple-by-type", "downloads-cleanup", "photos-by-date"] {
        let lab = Lab::awkward();
        let mut request = lab.request();
        request.preset = preset.into();
        let plan = lab.engine().preview(&request, Arc::default()).unwrap();
        let short = |path: &Path| path.strip_prefix(&lab.root).unwrap().display().to_string();
        let moves: Vec<_> = plan
            .moves()
            .iter()
            .map(|m| format!("{} → {} ({})", short(&m.src), short(&m.dst), m.reason))
            .collect();
        let skips: Vec<_> = plan
            .skips()
            .iter()
            .map(|s| format!("{}: {}", short(&s.path), s.reason))
            .collect();
        let units: Vec<_> = plan
            .units()
            .iter()
            .map(|u| {
                format!(
                    "{}: {}; {:?}",
                    short(&u.unit.path),
                    u.unit.signal,
                    u.outcome
                )
            })
            .collect();
        insta::assert_yaml_snapshot!(format!("{preset}-moves"), moves);
        insta::assert_yaml_snapshot!(format!("{preset}-stays"), (skips, units));
        insta::assert_yaml_snapshot!(format!("{preset}-view"), PlanView::new(&plan), {
            ".id" => "[id]",
            ".units[].path" => "[path]",
        });
    }
}
