//! The syntax of captions and ref texts: light Markdown with refs.
//!
//! Only this module reads it. Everything that is not paragraphs, line breaks, emphasis,
//! strong text, lists, web links or refs is literal text, HTML included.

mod inline;
mod render;
mod write;

use std::ops::Range;

use crate::domain::Segment;

pub use render::{ContentNode, Shown, render};
pub use write::{label_text, link_text, plain_name, rewrite, tag_text, write_path};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Form {
    /// `[[Type/Name]]`, shown in the text.
    Link,
    /// `#Type/Name` or `#[[Type/Name]]`, listed beside the text.
    Tag,
}

/// A reference written in a text. Ranges are in bytes of the text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reference {
    pub form: Form,
    pub span: Range<usize>,
    /// The path alone, without brackets, `#` or label.
    pub path: Range<usize>,
    /// The label of a link, as written.
    pub label: Option<Range<usize>>,
    /// Absent when the path is malformed.
    pub segments: Option<Vec<Segment>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Inline {
    Text(String),
    LineBreak,
    Emphasis(Vec<Inline>),
    Strong(Vec<Inline>),
    WebLink {
        address: String,
        children: Vec<Inline>,
    },
    /// An index in the references of the document.
    Reference(usize),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Block {
    Paragraph(Vec<Inline>),
    List {
        ordered: bool,
        items: Vec<Vec<Inline>>,
    },
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Document {
    pub blocks: Vec<Block>,
    /// In the order they are written.
    pub references: Vec<Reference>,
}

/// The text of a list marker line: whether the list is ordered, and where its content starts.
fn list_marker(line: &str) -> Option<(bool, usize)> {
    let indent = line.len() - line.trim_start_matches([' ', '\t']).len();
    let rest = &line[indent..];
    let digits = rest.len() - rest.trim_start_matches(|c: char| c.is_ascii_digit()).len();
    let (ordered, marker) = if digits == 0 {
        rest.starts_with(['-', '*', '+']).then_some((false, 1))?
    } else {
        (digits <= 9 && rest[digits..].starts_with(['.', ')'])).then_some((true, digits + 1))?
    };
    let after = &rest[marker..];
    let spaces = after.len() - after.trim_start_matches([' ', '\t']).len();
    (spaces > 0 && !after.trim().is_empty()).then_some((ordered, indent + marker + spaces))
}

enum Open {
    Nothing,
    Paragraph(Range<usize>),
    List(bool, Vec<Range<usize>>),
}

fn close(raw: &str, open: &mut Open, document: &mut Document) {
    match std::mem::replace(open, Open::Nothing) {
        Open::Nothing => {}
        Open::Paragraph(range) => {
            let content = inline::parse(raw, range, &mut document.references);
            document.blocks.push(Block::Paragraph(content));
        }
        Open::List(ordered, items) => {
            let items = items
                .into_iter()
                .map(|range| inline::parse(raw, range, &mut document.references))
                .collect();
            document.blocks.push(Block::List { ordered, items });
        }
    }
}

#[must_use]
pub fn parse(raw: &str) -> Document {
    let mut document = Document::default();
    let mut open = Open::Nothing;
    let mut offset = 0;
    for whole in raw.split_inclusive('\n') {
        let start = offset;
        offset += whole.len();
        let line = whole.trim_end_matches(['\n', '\r']);
        let end = start + line.len();
        if line.trim().is_empty() {
            close(raw, &mut open, &mut document);
        } else if let Some((ordered, content)) = list_marker(line) {
            match &mut open {
                Open::List(kind, items) if *kind == ordered => items.push(start + content..end),
                _ => {
                    close(raw, &mut open, &mut document);
                    open = Open::List(ordered, std::iter::once(start + content..end).collect());
                }
            }
        } else {
            let indented = line.starts_with([' ', '\t']);
            match &mut open {
                Open::Paragraph(range) => range.end = end,
                Open::List(_, items) if indented => {
                    if let Some(item) = items.last_mut() {
                        item.end = end;
                    }
                }
                _ => {
                    close(raw, &mut open, &mut document);
                    open = Open::Paragraph(start..end);
                }
            }
        }
    }
    close(raw, &mut open, &mut document);
    document
}

/// The offset in UTF-16 units of a byte offset.
#[must_use]
pub fn utf16_offset(raw: &str, byte: usize) -> u32 {
    u32::try_from(raw[..byte].encode_utf16().count()).unwrap_or(u32::MAX)
}

#[cfg(test)]
mod tests;
