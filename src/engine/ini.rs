//! The INI dialect of systemd unit files, as systemd.syntax(7) describes it.

use std::ops::Range;

use super::error::Error;

/// A section header, with the byte offset just past its line ending.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Section {
    pub name: String,
    pub end: usize,
}

/// A `Key=Value` line, which may span continuation lines, with the byte range of its value in
/// the file. The value has each continuation backslash replaced by a space, as systemd reads it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Assignment {
    pub section: String,
    pub key: String,
    pub value: String,
    pub span: Range<usize>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Document {
    pub sections: Vec<Section>,
    pub assignments: Vec<Assignment>,
}

/// Physical lines joined by trailing backslashes, before they are classified.
struct Logical {
    line: usize,
    start: usize,
    text: String,
}

impl Document {
    pub fn parse(text: &str) -> Result<Self, Error> {
        let mut document = Self::default();
        let mut pending: Option<Logical> = None;
        let mut start = 0;
        for (index, raw) in text.split_inclusive('\n').enumerate() {
            let line_start = start;
            start += raw.len();
            let content = raw
                .strip_suffix('\n')
                .map_or(raw, |line| line.strip_suffix('\r').unwrap_or(line));
            if content.trim_start().starts_with(['#', ';']) {
                continue;
            }
            let mut logical = pending.take().unwrap_or(Logical {
                line: index + 1,
                start: line_start,
                text: String::new(),
            });
            logical.text.push_str(content);
            if ends_with_continuation(content) {
                logical.text.pop();
                logical.text.push(' ');
                pending = Some(logical);
                continue;
            }
            document.push(text, &logical, line_start + content.len(), start)?;
        }
        if let Some(logical) = pending {
            document.push(text, &logical, text.len(), text.len())?;
        }
        Ok(document)
    }

    pub fn has_section(&self, name: &str) -> bool {
        self.sections.iter().any(|section| section.name == name)
    }

    /// Every assignment of `key` in the sections named `section`, in file order.
    pub fn values<'a>(
        &'a self,
        section: &'a str,
        key: &'a str,
    ) -> impl Iterator<Item = &'a Assignment> {
        self.assignments
            .iter()
            .filter(move |assignment| assignment.section == section && assignment.key == key)
    }

    /// The assignment of `key` that takes effect: the last one.
    pub fn last<'a>(&'a self, section: &'a str, key: &'a str) -> Option<&'a Assignment> {
        self.values(section, key).last()
    }

    /// Classifies a logical line whose text ends at byte `content_end` of `text`, and whose line
    /// ending ends at `line_end`.
    fn push(
        &mut self,
        text: &str,
        logical: &Logical,
        content_end: usize,
        line_end: usize,
    ) -> Result<(), Error> {
        let syntax = || Error::Syntax { line: logical.line };
        let line = logical.text.trim();
        if line.is_empty() {
            return Ok(());
        }
        if let Some(header) = line.strip_prefix('[') {
            let name = header.strip_suffix(']').ok_or_else(syntax)?;
            self.sections.push(Section {
                name: name.to_owned(),
                end: line_end,
            });
            return Ok(());
        }
        let section = self.sections.last().ok_or_else(syntax)?.name.clone();
        let (key, value) = line.split_once('=').ok_or_else(syntax)?;
        if key.trim_end().is_empty() {
            return Err(syntax());
        }
        let original = &text[logical.start..content_end];
        let after_equals = logical.start + original.find('=').ok_or_else(syntax)? + 1;
        let value_start = content_end - text[after_equals..content_end].trim_start().len();
        let value_end = value_start + text[value_start..content_end].trim_end().len();
        self.assignments.push(Assignment {
            section,
            key: key.trim_end().to_owned(),
            value: value.trim_start().to_owned(),
            span: value_start..value_end,
        });
        Ok(())
    }
}

/// Whether `line` ends with a backslash that is not itself escaped by a backslash.
fn ends_with_continuation(line: &str) -> bool {
    let backslashes = line.bytes().rev().take_while(|&byte| byte == b'\\').count();
    backslashes % 2 == 1
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assignments(text: &str) -> Vec<(String, String, String)> {
        Document::parse(text)
            .unwrap()
            .assignments
            .into_iter()
            .map(|assignment| (assignment.section, assignment.key, assignment.value))
            .collect()
    }

    fn triple(section: &str, key: &str, value: &str) -> (String, String, String) {
        (section.into(), key.into(), value.into())
    }

    #[test]
    fn parse_reads_sections_assignments_and_comments() {
        let cases = [
            ("[A]\nk=v\n", vec![triple("A", "k", "v")]),
            ("[A]\n  k  =  v w  \n", vec![triple("A", "k", "v w")]),
            ("[A]\r\nk=v\r\n", vec![triple("A", "k", "v")]),
            ("[A]\nk=\n", vec![triple("A", "k", "")]),
            ("[A]\nk=a=b\n", vec![triple("A", "k", "a=b")]),
            ("# c\n; c\n[A]\n  # c\nk=v", vec![triple("A", "k", "v")]),
            (
                "[A]\nk=1\n[B]\nk=2\n[A]\nk=3\n",
                vec![
                    triple("A", "k", "1"),
                    triple("B", "k", "2"),
                    triple("A", "k", "3"),
                ],
            ),
            ("\n\n", vec![]),
        ];
        for (text, expected) in cases {
            assert_eq!(assignments(text), expected, "{text:?}");
        }
    }

    #[test]
    fn a_trailing_backslash_continues_the_line_and_skips_comment_lines() {
        let cases = [
            ("[A]\nk=a \\\n  b\n", "a    b"),
            ("[A]\nk=a\\\n# c\nb\n", "a b"),
            ("[A]\nk=a\\\\\n", "a\\\\"),
            ("[A]\nk=a\\\r\nb\r\n", "a b"),
            ("[A]\nk=a\\", "a"),
        ];
        for (text, expected) in cases {
            assert_eq!(
                assignments(text),
                vec![triple("A", "k", expected)],
                "{text:?}"
            );
        }
    }

    #[test]
    fn the_span_covers_the_value_in_the_file() {
        let cases = [
            ("[A]\nk=v\n", "v"),
            ("[A]\n k = v w \r\n", "v w"),
            ("[A]\nk=\n", ""),
            ("[A]\nk=a \\\n b\n", "a \\\n b"),
        ];
        for (text, expected) in cases {
            let document = Document::parse(text).unwrap();
            let span = document.assignments[0].span.clone();
            assert_eq!(&text[span], expected, "{text:?}");
        }
    }

    #[test]
    fn a_section_ends_after_its_line_ending() {
        let cases = [("[A]\nk=v", 4), ("[A]\r\n", 5), ("[A]", 3)];
        for (text, end) in cases {
            assert_eq!(
                Document::parse(text).unwrap().sections[0].end,
                end,
                "{text:?}"
            );
        }
    }

    #[test]
    fn malformed_lines_are_syntax_errors_with_their_line_number() {
        let cases = [
            ("[A\n", 1),
            ("k=v\n", 1),
            ("[A]\nnot an assignment\n", 2),
            ("[A]\n = v\n", 2),
        ];
        for (text, line) in cases {
            assert!(
                matches!(Document::parse(text), Err(Error::Syntax { line: found }) if found == line),
                "{text:?}"
            );
        }
    }

    #[test]
    fn lookups_find_every_and_the_last_assignment() {
        let document = Document::parse("[A]\nk=1\n[B]\nk=2\n[A]\nk=3\nj=4\n").unwrap();
        let values: Vec<_> = document
            .values("A", "k")
            .map(|assignment| assignment.value.as_str())
            .collect();
        assert_eq!(values, ["1", "3"]);
        assert_eq!(document.last("A", "k").unwrap().value, "3");
        assert!(document.last("C", "k").is_none());
        assert!(document.has_section("B"));
        assert!(!document.has_section("C"));
    }
}
