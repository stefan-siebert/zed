//! Files on the Linux clipboard, for Wayland and X11 alike.
//!
//! Three ways are in use. `text/uri-list` names the files and nothing else.
//! GNOME's (and most GTK file managers') `x-special/gnome-copied-files`
//! starts with a line saying `cut` or `copy`; MATE's Caja has the same under
//! a name of its own, and pastes nothing else. KDE puts
//! `application/x-kde-cutselection` beside the plain list, `1` for a cut.
//! Elane's own files are offered in all of them.

use std::{
    os::unix::ffi::OsStrExt as _,
    path::{Path, PathBuf},
};

use gpui::{ClipboardEntry, ClipboardItem, ExternalPaths, FileOperation};
use url::Url;

pub(crate) const URI_LIST: &str = "text/uri-list";
pub(crate) const GNOME_COPIED_FILES: &str = "x-special/gnome-copied-files";
pub(crate) const MATE_COPIED_FILES: &str = "x-special/mate-copied-files";
pub(crate) const KDE_CUT_SELECTION: &str = "application/x-kde-cutselection";

/// The files in `item`, and whether they were cut.
fn files_of(item: &ClipboardItem) -> Option<(&[PathBuf], FileOperation)> {
    let paths = item.entries().iter().find_map(|entry| match entry {
        ClipboardEntry::ExternalPaths(paths) => Some(paths.0.as_slice()),
        _ => None,
    })?;
    let operation = item
        .entries()
        .iter()
        .find_map(|entry| match entry {
            ClipboardEntry::FileOperation(operation) => Some(*operation),
            _ => None,
        })
        .unwrap_or(FileOperation::Copy);
    Some((paths, operation))
}

/// Every format `item`'s files are offered in, with its bytes; none for an
/// item without files.
pub(crate) fn formats_of(item: &ClipboardItem) -> Vec<(&'static str, Vec<u8>)> {
    let Some((paths, operation)) = files_of(item) else {
        return Vec::new();
    };
    let cut = operation == FileOperation::Move;
    let uris: Vec<String> = paths.iter().map(|path| file_uri(path)).collect();

    let mut uri_list = uris.join("\r\n");
    uri_list.push_str("\r\n");
    let copied_files = format!("{}\n{}", if cut { "cut" } else { "copy" }, uris.join("\n"));

    let mut formats = vec![
        (GNOME_COPIED_FILES, copied_files.clone().into_bytes()),
        (MATE_COPIED_FILES, copied_files.into_bytes()),
        (URI_LIST, uri_list.into_bytes()),
    ];
    if cut {
        formats.push((KDE_CUT_SELECTION, b"1".to_vec()));
    }
    formats
}

/// `file://` and the path's bytes, percent-encoded: a name need not be UTF-8.
fn file_uri(path: &Path) -> String {
    use std::fmt::Write as _;
    let absolute = Path::new("/").join(path);
    let mut uri = String::from("file://");
    for &byte in absolute.as_os_str().as_bytes() {
        match byte {
            // RFC 3986 unreserved characters and the path separator
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' | b'/' => {
                uri.push(byte as char)
            }
            _ => write!(uri, "%{byte:02X}").expect("writing to a String"),
        }
    }
    uri
}

/// The item for a `text/uri-list`; `None` if it names no local file, as a
/// link copied in a browser. `cut` is KDE's marker beside it.
pub(crate) fn parse_uri_list(bytes: &[u8], cut: bool) -> Option<ClipboardItem> {
    let text = std::str::from_utf8(bytes).ok()?;
    item_of(text.lines(), cut)
}

/// The item for [`GNOME_COPIED_FILES`] and [`MATE_COPIED_FILES`].
pub(crate) fn parse_copied_files(bytes: &[u8]) -> Option<ClipboardItem> {
    let text = std::str::from_utf8(bytes).ok()?;
    let mut lines = text.lines();
    let cut = match lines.next()?.trim() {
        "cut" => true,
        "copy" => false,
        _ => return None,
    };
    item_of(lines, cut)
}

/// Whether the bytes of [`KDE_CUT_SELECTION`] say the files were cut.
pub(crate) fn is_kde_cut(bytes: &[u8]) -> bool {
    bytes.first() == Some(&b'1')
}

fn item_of<'a>(lines: impl Iterator<Item = &'a str>, cut: bool) -> Option<ClipboardItem> {
    let mut paths = Vec::new();
    for line in lines {
        // Some programs end the list with a NUL.
        let line = line.trim_matches(|character: char| character.is_whitespace() || character == '\0');
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        match Url::parse(line).ok().and_then(|url| {
            (url.scheme() == "file").then(|| url.to_file_path().ok())?
        }) {
            Some(path) => paths.push(path),
            None => log::warn!("clipboard: an entry that is no local file is left out"),
        }
    }
    if paths.is_empty() {
        return None;
    }
    let operation = if cut {
        FileOperation::Move
    } else {
        FileOperation::Copy
    };
    Some(ClipboardItem {
        entries: vec![
            ClipboardEntry::ExternalPaths(ExternalPaths(paths.into())),
            ClipboardEntry::FileOperation(operation),
        ],
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ffi::OsStr;

    fn item(paths: &[&Path], operation: FileOperation) -> ClipboardItem {
        ClipboardItem {
            entries: vec![
                ClipboardEntry::ExternalPaths(ExternalPaths(
                    paths.iter().map(|path| path.to_path_buf()).collect(),
                )),
                ClipboardEntry::FileOperation(operation),
            ],
        }
    }

    fn bytes_as(item: &ClipboardItem, format: &str) -> Option<Vec<u8>> {
        formats_of(item)
            .into_iter()
            .find_map(|(name, bytes)| (name == format).then_some(bytes))
    }

    /// Whatever the name: a space, a percent sign, an umlaut, a line break,
    /// bytes that are no UTF-8.
    #[test]
    fn files_survive_every_format() {
        let latin1 = Path::new(OsStr::from_bytes(b"/tmp/\xdcbung.txt"));
        let paths = [
            Path::new("/tmp/a b"),
            Path::new("/tmp/100%25"),
            Path::new("/tmp/Übung"),
            Path::new("/tmp/two\nlines"),
            latin1,
        ];
        for operation in [FileOperation::Copy, FileOperation::Move] {
            let item = item(&paths, operation);
            for format in [GNOME_COPIED_FILES, MATE_COPIED_FILES] {
                let bytes = bytes_as(&item, format).expect("offered");
                assert_eq!(parse_copied_files(&bytes).as_ref(), Some(&item));
            }
            let list = bytes_as(&item, URI_LIST).expect("offered");
            let cut = bytes_as(&item, KDE_CUT_SELECTION).is_some_and(|bytes| is_kde_cut(&bytes));
            assert_eq!(parse_uri_list(&list, cut).as_ref(), Some(&item));
        }
    }

    #[test]
    fn the_formats_are_spelled_as_the_file_managers_read_them() {
        let item = item(&[Path::new("/a b"), Path::new("/c")], FileOperation::Move);
        for format in ["x-special/gnome-copied-files", "x-special/mate-copied-files"] {
            assert_eq!(
                bytes_as(&item, format).as_deref(),
                Some(&b"cut\nfile:///a%20b\nfile:///c"[..])
            );
        }
        assert_eq!(
            bytes_as(&item, URI_LIST).as_deref(),
            Some(&b"file:///a%20b\r\nfile:///c\r\n"[..])
        );
        assert_eq!(bytes_as(&item, KDE_CUT_SELECTION).as_deref(), Some(&b"1"[..]));
    }

    #[test]
    fn what_names_no_local_file_is_no_file_item() {
        assert!(formats_of(&ClipboardItem::new_string("text".into())).is_empty());
        assert_eq!(parse_uri_list(b"https://example.org/\r\n", false), None);
        assert_eq!(parse_uri_list(b"# only a comment\r\n", false), None);
        assert_eq!(parse_uri_list(b"", false), None);
        assert_eq!(parse_copied_files(b"copy"), None);
        assert_eq!(parse_copied_files(b"file:///a"), None);
        assert_eq!(parse_copied_files(b"\xff\xfe"), None);
    }

    /// A list with a comment and a remote entry keeps its local files.
    #[test]
    fn a_mixed_list_keeps_its_local_files() {
        assert_eq!(
            parse_uri_list(b"# c\r\nsftp://host/x\r\nfile:///a\r\n\0", false),
            Some(item(&[Path::new("/a")], FileOperation::Copy))
        );
    }
}
