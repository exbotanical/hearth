use std::fs;
use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

use tempfile::NamedTempFile;

use super::error::Error;
use super::ini::Document;
use super::unit::SECTION;

/// Sets `Enabled=` in the `[X-Hearth]` section of the unit file at `path`, keeping every other
/// byte of the file.
pub fn set_enabled(path: &Path, enabled: bool) -> Result<(), Error> {
    let text = fs::read_to_string(path).map_err(|source| Error::Read {
        path: path.to_path_buf(),
        source,
    })?;
    let edited = with_enabled(&text, enabled).ok_or_else(|| Error::NoHearthSection {
        path: path.to_path_buf(),
    })?;
    write_atomic(path, edited.as_bytes())
}

/// Replaces the value of the `Enabled=` that takes effect, or inserts `Enabled=` after the last
/// `[X-Hearth]` header when the section sets none. Returns `None` when the text has no
/// `[X-Hearth]` section or is not a valid unit file.
fn with_enabled(text: &str, enabled: bool) -> Option<String> {
    let value = if enabled { "yes" } else { "no" };
    let document = Document::parse(text).ok()?;
    if let Some(assignment) = document.last(SECTION, "Enabled") {
        let mut edited = text.to_owned();
        edited.replace_range(assignment.span.clone(), value);
        return Some(edited);
    }
    let header = document
        .sections
        .iter()
        .rev()
        .find(|section| section.name == SECTION)?;
    let line_ending = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let (before, after) = text.split_at(header.end);
    let line = if before.ends_with('\n') {
        format!("Enabled={value}{line_ending}")
    } else {
        format!("{line_ending}Enabled={value}")
    };
    Some([before, &line, after].concat())
}

/// Replaces `path` with `contents` by renaming a file written beside it, so that a reader sees
/// either the old or the new contents. The file keeps its mode.
fn write_atomic(path: &Path, contents: &[u8]) -> Result<(), Error> {
    let error = |source| Error::Write {
        path: path.to_path_buf(),
        source,
    };
    let mode = fs::metadata(path).map_err(error)?.permissions().mode();
    let parent = path.parent().unwrap_or(Path::new("/"));
    let mut file = NamedTempFile::new_in(parent).map_err(error)?;
    file.write_all(contents).map_err(error)?;
    file.as_file()
        .set_permissions(fs::Permissions::from_mode(mode))
        .map_err(error)?;
    file.persist(path).map_err(|persist| error(persist.error))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    type Expect = fn(&Error) -> bool;

    const GOLDEN: [(&str, bool); 6] = [
        ("replace", false),
        ("replace-spaced", true),
        ("crlf-comments", false),
        ("insert", false),
        ("insert-crlf-no-final-newline", true),
        ("last-of-two-sections", true),
    ];

    fn golden(name: &str, extension: &str) -> String {
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("testdata/edit")
            .join(format!("{name}.{extension}"));
        fs::read_to_string(path).unwrap()
    }

    #[test]
    fn with_enabled_changes_only_the_enabled_line() {
        for (name, enabled) in GOLDEN {
            assert_eq!(
                with_enabled(&golden(name, "before"), enabled).as_deref(),
                Some(golden(name, "after").as_str()),
                "{name}"
            );
        }
    }

    #[test]
    fn with_enabled_needs_a_valid_file_with_the_section() {
        for text in ["[Service]\nEnabled=yes\n", "[X-Hearth\n"] {
            assert_eq!(with_enabled(text, true), None, "{text}");
        }
    }

    #[test]
    fn set_enabled_rewrites_the_file_and_keeps_its_mode() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.service");
        fs::write(&path, "[X-Hearth]\nEnabled=yes\n").unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();
        set_enabled(&path, false).unwrap();
        assert_eq!(
            (
                fs::read_to_string(&path).unwrap(),
                fs::metadata(&path).unwrap().permissions().mode() & 0o777,
                fs::read_dir(dir.path()).unwrap().count()
            ),
            ("[X-Hearth]\nEnabled=no\n".into(), 0o600, 1)
        );
    }

    #[test]
    fn set_enabled_reports_each_failure() {
        let dir = tempfile::tempdir().unwrap();
        let plain = dir.path().join("plain.service");
        fs::write(&plain, "[Service]\n").unwrap();
        let cases: [(&Path, Expect); 2] = [
            (&dir.path().join("missing"), |e| {
                matches!(e, Error::Read { .. })
            }),
            (&plain, |e| matches!(e, Error::NoHearthSection { .. })),
        ];
        for (path, expected) in cases {
            let error = set_enabled(path, true).unwrap_err();
            assert!(expected(&error), "{error:?}");
        }
    }

    #[test]
    fn write_atomic_reports_a_missing_file() {
        let dir = tempfile::tempdir().unwrap();
        assert!(matches!(
            write_atomic(&dir.path().join("missing"), b""),
            Err(Error::Write { .. })
        ));
    }
}
