#![no_main]
//! A destination that parses must give folder names that stay inside.
use libfuzzer_sys::fuzz_target;
use tori_core::Template;

fuzz_target!(|input: (&str, &str)| {
    let (text, ext) = input;
    if let Ok(template) = Template::parse(text) {
        let date = jiff::civil::Date::new(2026, 12, 26).ok();
        for part in template.expand(date, ext).unwrap() {
            assert!(!part.is_empty() && part != "." && part != "..", "{part:?}");
            assert!(!part.contains(['/', '\\', ':', '\0']), "{part:?}");
            assert!(!part.ends_with(['.', ' ']), "{part:?}");
        }
    }
});
