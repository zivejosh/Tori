//! File and folder names: what is legal, what counts as the same, and how to
//! make one unique.

use unicode_normalization::UnicodeNormalization;

/// Two names with the same key are the same file on Windows and default macOS.
pub(crate) fn key(name: &str) -> String {
    if name.is_ascii() {
        // Most names, and the same answer for a tenth of the work.
        return name.to_ascii_lowercase();
    }
    full_key(name)
}

fn full_key(name: &str) -> String {
    let lower: String = name.nfc().flat_map(char::to_lowercase).collect();
    lower.nfc().collect()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum NameProblem {
    Empty,
    BadCharacter(char),
    Reserved,
    TrailingDotOrSpace,
    TooLong,
}

impl std::fmt::Display for NameProblem {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            NameProblem::Empty => write!(f, "a folder needs a name"),
            NameProblem::BadCharacter(c) => write!(f, "{c:?} is not allowed in a name"),
            NameProblem::Reserved => write!(f, "Windows keeps this name for itself"),
            NameProblem::TrailingDotOrSpace => write!(f, "a name cannot end in a dot or a space"),
            NameProblem::TooLong => write!(f, "the name is too long"),
        }
    }
}

/// Check a name against the rules of every supported OS at once, so that a
/// structure made on one computer works on another.
pub(crate) fn check_portable(name: &str) -> Result<(), NameProblem> {
    if name.is_empty() || name == "." || name == ".." {
        return Err(NameProblem::Empty);
    }
    if let Some(c) = name
        .chars()
        .find(|c| c.is_control() || r#"<>:"/\|?*"#.contains(*c))
    {
        return Err(NameProblem::BadCharacter(c));
    }
    if name.ends_with(['.', ' ']) {
        return Err(NameProblem::TrailingDotOrSpace);
    }
    let stem = name
        .split('.')
        .next()
        .unwrap_or(name)
        .trim_end()
        .to_uppercase();
    let numbered = |prefix: &str| {
        stem.strip_prefix(prefix).is_some_and(|rest| {
            matches!(
                rest,
                "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "¹" | "²" | "³"
            )
        })
    };
    if matches!(
        stem.as_str(),
        "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$"
    ) || numbered("COM")
        || numbered("LPT")
    {
        return Err(NameProblem::Reserved);
    }
    check_length(name)
}

/// The longest name every supported file system can hold.
pub(crate) fn check_length(name: &str) -> Result<(), NameProblem> {
    if name.len() > 255 || name.encode_utf16().count() > 255 {
        return Err(NameProblem::TooLong);
    }
    Ok(())
}

/// `report.pdf` → `report (2).pdf`. Folders have no extension to preserve.
pub(crate) fn with_suffix(name: &str, n: u32, is_dir: bool) -> String {
    let (stem, ext) = if is_dir { (name, "") } else { split_ext(name) };
    format!("{stem} ({n}){ext}")
}

/// Split before the extension, keeping `.tar.gz` and friends in one piece.
fn split_ext(name: &str) -> (&str, &str) {
    match name.rfind('.') {
        None | Some(0) => (name, ""),
        Some(dot) => {
            let (stem, ext) = name.split_at(dot);
            // `checked` because the last four bytes may cut a character in half.
            let tar = stem.len().checked_sub(4).filter(|at| {
                stem.split_at_checked(*at)
                    .is_some_and(|(s, tar)| !s.is_empty() && tar.eq_ignore_ascii_case(".tar"))
            });
            tar.map_or((stem, ext), |at| name.split_at(at))
        }
    }
}

/// Lower-case extension without the dot, or an empty string.
pub(crate) fn extension(name: &str) -> String {
    match name.rsplit_once('.') {
        None | Some(("", _)) => String::new(),
        Some((_, ext)) => ext.to_lowercase(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_ignore_case_and_unicode_form() {
        assert_eq!(key("Report.PDF"), key("report.pdf"));
        assert_eq!(key("Caf\u{e9}"), key("cafe\u{301}"));
        assert_ne!(key("a"), key("b"));
    }

    proptest::proptest! {
        #[test]
        fn the_short_way_to_a_key_gives_the_same_one(name in "[ -~]{0,40}") {
            proptest::prop_assert_eq!(key(&name), full_key(&name));
        }
    }

    #[test]
    fn illegal_names_are_caught_on_every_os() {
        for bad in [
            "", "..", "CON", "nul.txt", "com1", "LPT9.log", "a:b", "a/b", "x.", "x ", "a\u{7}",
        ] {
            assert!(check_portable(bad).is_err(), "{bad:?}");
        }
        for good in [
            "Console",
            "COM10",
            "2026 Fall",
            "日本",
            "Older than 30 days - review",
        ] {
            assert!(check_portable(good).is_ok(), "{good:?}");
        }
        assert!(check_portable(&"é".repeat(128)).is_err());
    }

    #[test]
    fn suffix_keeps_the_extension() {
        assert_eq!(with_suffix("Resume.pdf", 2, false), "Resume (2).pdf");
        assert_eq!(with_suffix("a.tar.gz", 3, false), "a (3).tar.gz");
        assert_eq!(with_suffix("README", 2, false), "README (2)");
        assert_eq!(with_suffix(".tar.gz", 2, false), ".tar (2).gz");
        assert_eq!(with_suffix("v1.2", 2, true), "v1.2 (2)");
        assert_eq!(with_suffix("日本語.x", 2, false), "日本語 (2).x");
    }
}
