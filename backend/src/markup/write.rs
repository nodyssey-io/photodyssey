//! Writing references, and changing them in a text without touching the rest.

use std::ops::Range;

use super::inline::{may_precede_tag, plain_tag_length, unescape};
use crate::domain::Segment;

fn escape(name: &str, into: &mut String) {
    let brackets = name.contains("[[");
    for character in name.chars() {
        if matches!(character, '\\' | '/' | '|' | ']') || brackets && character == '[' {
            into.push('\\');
        }
        into.push(character);
    }
}

/// `Country/France/City/Paris`, with the reserved characters escaped.
#[must_use]
pub fn write_path(segments: &[Segment]) -> String {
    let mut path = String::new();
    for segment in segments {
        if !path.is_empty() {
            path.push('/');
        }
        escape(&segment.ref_type, &mut path);
        path.push('/');
        escape(&segment.name, &mut path);
    }
    path
}

#[must_use]
pub fn link_text(segments: &[Segment]) -> String {
    format!("[[{}]]", write_path(segments))
}

/// A tag to put between `before` and `after`: in brackets when it would not be read whole
/// without them.
#[must_use]
pub fn tag_text(segments: &[Segment], before: &str, after: &str) -> String {
    let path = write_path(segments);
    let mut followed = path.clone();
    // Enough of what follows to tell where the tag would end.
    followed.extend(after.chars().take_while(|c| !c.is_whitespace()));
    let plain = may_precede_tag(before.chars().next_back())
        && !path.contains(char::is_whitespace)
        && plain_tag_length(&followed) == Some(path.len());
    if plain {
        format!("#{path}")
    } else {
        format!("#[[{path}]]")
    }
}

/// What a link shows: its label, without escapes.
#[must_use]
pub fn label_text(label: &str) -> String {
    unescape(label)
}

/// A name written as plain text, so that it cannot be read as syntax.
#[must_use]
pub fn plain_name(name: &str) -> String {
    let mut plain = String::new();
    for character in name.chars() {
        if matches!(character, '\\' | '`' | '*' | '_' | '[' | '#' | '<') {
            plain.push('\\');
        }
        plain.push(character);
    }
    plain
}

/// The text with these ranges replaced. Ranges are in order and apart; every other byte
/// stays.
#[must_use]
pub fn rewrite(raw: &str, edits: &[(Range<usize>, String)]) -> String {
    let mut text = String::with_capacity(raw.len());
    let mut end = 0;
    for (range, replacement) in edits {
        text.push_str(&raw[end..range.start]);
        text.push_str(replacement);
        end = range.end;
    }
    text.push_str(&raw[end..]);
    text
}
