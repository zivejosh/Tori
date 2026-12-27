//! Working out how to put a run back.

use crate::Result;
use crate::exec::{self, Fs};
use crate::journal::{Item, Journal, MoveId, RunId};
use crate::model::Reason;
use serde::Deserialize;
use std::path::{Path, PathBuf};

/// Which moves of a run to undo.
#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "what", rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub enum UndoScope {
    All,
    /// Everything that went into one folder.
    Folder {
        label: String,
    },
    File {
        id: MoveId,
    },
}

/// The moves that reverse a run, newest first.
pub(crate) fn items<F: Fs>(
    fs: &F,
    journal: &Journal,
    run: RunId,
    scope: &UndoScope,
) -> Result<Vec<Item>> {
    let mut items = Vec::new();
    for entry in journal.undoable(run)? {
        let wanted = match scope {
            UndoScope::All => true,
            UndoScope::Folder { label } => entry.item.to == *label,
            UndoScope::File { id } => entry.id == *id,
        };
        if !wanted || entry.item.undoes.is_some() {
            continue;
        }
        let i = entry.item;
        // Someone may have put it back already.
        if !exec::is_at(fs, &i, &i.dst) && exec::is_at(fs, &i, &i.src) {
            journal.mark_undone(entry.id)?;
            continue;
        }
        items.push(Item {
            // The old folder may be gone, so rebuild from what still exists.
            base: nearest_folder(fs, &i.src),
            src: i.dst,
            dst: i.src,
            reason: Reason::Undo,
            from: i.to,
            to: i.from,
            undoes: Some(entry.id),
            ..i
        });
    }
    Ok(items)
}

fn nearest_folder<F: Fs>(fs: &F, path: &Path) -> PathBuf {
    path.ancestors()
        .skip(1)
        .find(|dir| fs.stat(dir).is_ok_and(|s| s.is_dir()))
        .unwrap_or(path)
        .to_path_buf()
}
