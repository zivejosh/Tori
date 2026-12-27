//! What kind of file is this? Cheapest test first, and never write.

use crate::model::Kind;
use infer::MatcherType as T;
use jiff::{Timestamp, ZonedDateTime, civil::Date, tz::TimeZone};
use std::fs::File;
use std::io::{BufReader, Read};
use std::path::Path;

/// Decide from the extension alone. `None` means the extension settles nothing.
pub fn by_extension(ext: &str) -> Option<Kind> {
    Some(match ext {
        "pdf" | "doc" | "docx" | "docm" | "dot" | "dotx" | "odt" | "ott" | "rtf" | "txt" | "md"
        | "tex" | "pages" | "xls" | "xlsx" | "xlsm" | "ods" | "csv" | "tsv" | "numbers" | "ppt"
        | "pptx" | "pps" | "ppsx" | "odp" | "key" | "epub" | "mobi" | "azw3" | "djvu" | "xps"
        | "htm" | "html" | "mhtml" | "eml" | "msg" | "one" | "vsdx" | "odg" | "log" | "wpd" => {
            Kind::Document
        }
        "jpg" | "jpeg" | "jpe" | "png" | "gif" | "bmp" | "tif" | "tiff" | "webp" | "heic"
        | "heif" | "avif" | "jxl" | "svg" | "ico" | "raw" | "cr2" | "cr3" | "nef" | "arw"
        | "dng" | "orf" | "rw2" | "raf" | "psd" | "xcf" | "ai" => Kind::Image,
        "mp4" | "m4v" | "mov" | "avi" | "mkv" | "webm" | "wmv" | "flv" | "mpg" | "mpeg" | "3gp"
        | "ogv" | "m2ts" => Kind::Video,
        "mp3" | "m4a" | "wav" | "flac" | "ogg" | "oga" | "opus" | "aac" | "wma" | "aif"
        | "aiff" | "mid" | "midi" | "m4b" => Kind::Audio,
        "zip" | "rar" | "7z" | "tar" | "gz" | "tgz" | "bz2" | "tbz2" | "xz" | "txz" | "zst"
        | "lz" | "lzma" | "cab" | "iso" => Kind::Archive,
        "exe" | "msi" | "msix" | "msixbundle" | "appx" | "appxbundle" | "dmg" | "pkg" | "mpkg"
        | "deb" | "rpm" | "appimage" | "flatpak" | "flatpakref" | "snap" | "apk" => Kind::Installer,
        "py" | "js" | "mjs" | "jsx" | "tsx" | "rs" | "c" | "h" | "cpp" | "hpp" | "cc" | "cs"
        | "java" | "kt" | "go" | "rb" | "php" | "swift" | "sh" | "bash" | "ps1" | "bat" | "cmd"
        | "lua" | "pl" | "r" | "sql" | "css" | "scss" | "json" | "yaml" | "yml" | "toml"
        | "xml" | "ini" | "ipynb" | "vue" | "svelte" => Kind::Code,
        "ttf" | "otf" | "woff" | "woff2" | "ics" | "vcf" | "torrent" | "lnk" | "url" | "webloc"
        | "desktop" | "jar" | "stl" | "obj" | "blend" | "gpx" | "kml" | "srt" | "vtt" | "bak"
        | "db" | "sqlite" => Kind::Other,
        // Unknown, missing, or used for unrelated things ("ts", "dat", "bin").
        _ => return None,
    })
}

/// Decide from the first few kilobytes.
pub(crate) fn by_content(path: &Path) -> Kind {
    let mut start = Vec::new();
    let read = File::open(path).and_then(|f| f.take(8192).read_to_end(&mut start));
    if read.is_err() || start.is_empty() {
        return Kind::Unknown;
    }
    match infer::get(&start).map(|t| (t.matcher_type(), t.extension())) {
        Some((_, "deb" | "rpm" | "exe" | "msi" | "dmg")) => Kind::Installer,
        Some((T::Image, _)) => Kind::Image,
        Some((T::Video, _)) => Kind::Video,
        Some((T::Audio, _)) => Kind::Audio,
        Some((T::Archive, "pdf") | (T::Doc | T::Book, _)) => Kind::Document,
        Some((T::Archive, _)) => Kind::Archive,
        Some((T::Text, "sh")) => Kind::Code,
        Some((T::Text, _)) => Kind::Document,
        Some(_) => Kind::Other,
        // A video transport stream repeats 0x47 every 188 bytes.
        None if [0, 188, 376].iter().all(|i| start.get(*i) == Some(&0x47)) => Kind::Video,
        None => Kind::Unknown,
    }
}

/// When a photo was taken: from the camera if it says, or else the file's time.
pub(crate) fn photo_date(path: &Path, mtime_ns: i64) -> Option<Date> {
    exif_date(path).or_else(|| {
        let time = Timestamp::from_nanosecond(mtime_ns.into()).ok()?;
        Some(time.to_zoned_datetime(TimeZone::system()).date()).filter(|d| plausible(*d))
    })
}

fn exif_date(path: &Path) -> Option<Date> {
    let mut reader = BufReader::new(File::open(path).ok()?);
    let data = exif::Reader::new().read_from_container(&mut reader).ok()?;
    [exif::Tag::DateTimeOriginal, exif::Tag::DateTimeDigitized]
        .iter()
        .find_map(|tag| {
            let field = data.get_field(*tag, exif::In::PRIMARY)?;
            let exif::Value::Ascii(ref text) = field.value else {
                return None;
            };
            let when = exif::DateTime::from_ascii(text.first()?).ok()?;
            Date::new(
                when.year.try_into().ok()?,
                when.month.try_into().ok()?,
                when.day.try_into().ok()?,
            )
            .ok()
            .filter(|d| plausible(*d))
        })
}

/// A camera or disk with a dead clock says 1970 or 1980.
fn plausible(date: Date) -> bool {
    date.year() > 1980 && date <= ZonedDateTime::now().date().tomorrow().unwrap_or(Date::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn content_decides_when_the_name_does_not() {
        let dir = tempfile::tempdir().unwrap();
        let mut ts = vec![0u8; 600];
        for i in [0, 188, 376] {
            ts[i] = 0x47;
        }
        let cases: [(&[u8], Kind); 6] = [
            (b"%PDF-1.7\n", Kind::Document),
            (b"\x89PNG\r\n\x1a\n", Kind::Image),
            (b"PK\x03\x04", Kind::Archive),
            (&ts, Kind::Video),
            (b"", Kind::Unknown),
            (b"no idea what this is", Kind::Unknown),
        ];
        for (i, (bytes, kind)) in cases.into_iter().enumerate() {
            let path = tori_fixtures::put(dir.path(), &i.to_string(), bytes);
            assert_eq!(by_content(&path), kind, "case {i}");
        }
    }

    #[test]
    fn a_dead_clock_is_no_date() {
        assert_eq!(photo_date(Path::new("/nonexistent"), 0), None);
        assert!(photo_date(Path::new("/nonexistent"), 1_700_000_000_000_000_000).is_some());
    }
}
