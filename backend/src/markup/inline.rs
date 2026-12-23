//! What is inside a paragraph or a list item.

use std::ops::Range;

use unicode_normalization::char::is_combining_mark;

use super::{Form, Inline, Reference};
use crate::domain::{Segment, ref_name};

fn is_word(character: char) -> bool {
    character.is_alphanumeric() || is_combining_mark(character)
}

/// Whether a `#` after this character can start a plain tag.
pub(super) fn may_precede_tag(previous: Option<char>) -> bool {
    previous.is_none_or(|previous| {
        previous.is_whitespace()
            || !is_word(previous) && !matches!(previous, '#' | '\\' | '/' | '&')
    })
}

/// The parts of a path, separated by the slashes that are not escaped, as written.
fn split_path(path: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut start = 0;
    let mut characters = path.char_indices();
    while let Some((index, character)) = characters.next() {
        match character {
            '\\' => {
                characters.next();
            }
            '/' => {
                parts.push(&path[start..index]);
                start = index + 1;
            }
            _ => {}
        }
    }
    parts.push(&path[start..]);
    parts
}

pub(super) fn unescape(text: &str) -> String {
    let mut plain = String::with_capacity(text.len());
    let mut characters = text.chars().peekable();
    while let Some(character) = characters.next() {
        if character == '\\'
            && let Some(next) = characters.next_if(|next| "/|[]\\".contains(*next))
        {
            plain.push(next);
        } else {
            plain.push(character);
        }
    }
    plain
}

/// Deeper than any real tree: a longer path is a mistake, and resolving it would be slow.
const MAXIMUM_PATH_PAIRS: usize = 32;

fn segments(path: &str) -> Option<Vec<Segment>> {
    let parts = split_path(path);
    if !parts.len().is_multiple_of(2) || parts.len() > 2 * MAXIMUM_PATH_PAIRS {
        return None;
    }
    parts
        .chunks(2)
        .map(|pair| {
            Some(Segment {
                ref_type: ref_name(&unescape(pair[0]))?,
                name: ref_name(&unescape(pair[1]))?,
            })
        })
        .collect()
}

/// What `[[` at the start of `text` opens: the end of the path, where the label starts, and
/// the length of the whole.
fn brackets(text: &str) -> Option<(usize, Option<usize>, usize)> {
    if !text.starts_with("[[") || text.starts_with("[[[") {
        return None;
    }
    let mut pipe = None;
    let mut characters = text.char_indices().skip(2);
    while let Some((index, character)) = characters.next() {
        match character {
            '\\' => {
                if characters.next().is_some_and(|(_, next)| next == '\n') {
                    return None;
                }
            }
            '\n' => return None,
            '[' if text[index..].starts_with("[[") => return None,
            '|' if pipe.is_none() => pipe = Some(index),
            ']' if text[index..].starts_with("]]") => {
                let mut end = index;
                // A label may end with a bracket of its own.
                while pipe.is_some() && text[end + 2..].starts_with(']') {
                    end += 1;
                }
                return Some((pipe.unwrap_or(end), pipe.map(|_| end), end + 2));
            }
            _ => {}
        }
    }
    None
}

/// The length of the path of a plain tag, given what follows its `#`.
pub(super) fn plain_tag_length(text: &str) -> Option<usize> {
    let mut end = 0;
    let mut slash = false;
    let mut characters = text.char_indices().peekable();
    while let Some((index, character)) = characters.next() {
        if character.is_whitespace() {
            break;
        }
        match character {
            '\\' => {
                if let Some((next_index, next)) =
                    characters.next_if(|(_, next)| !next.is_whitespace())
                {
                    end = next_index + next.len_utf8();
                }
            }
            '/' => {
                slash = true;
                end = index + 1;
            }
            // Punctuation only belongs to the tag when something of the tag follows it.
            _ if is_word(character) => end = index + character.len_utf8(),
            _ => {}
        }
    }
    let slash_kept = slash && split_path(&text[..end]).len() > 1;
    (slash_kept && !text.starts_with('[')).then_some(end)
}

/// The length of a web address written as it is.
fn bare_address(text: &str) -> Option<usize> {
    let scheme = ["http://", "https://"].into_iter().find(|scheme| {
        text.get(..scheme.len())
            .is_some_and(|start| start.eq_ignore_ascii_case(scheme))
    })?;
    let mut end = text
        .find(|c: char| c.is_whitespace() || c == '<')
        .unwrap_or(text.len());
    // Closing brackets without their opening one do not belong to the address.
    let count = |wanted: char| text[..end].matches(wanted).count();
    let mut unopened_round = count(')').saturating_sub(count('('));
    let mut unopened_square = count(']').saturating_sub(count('['));
    while end > scheme.len() {
        let Some(last) = text[..end].chars().next_back() else {
            break;
        };
        match last {
            ')' if unopened_round > 0 => unopened_round -= 1,
            ']' if unopened_square > 0 => unopened_square -= 1,
            _ if ".,:;!?'\"*_~".contains(last) => {}
            _ => break,
        }
        end -= last.len_utf8();
    }
    (end > scheme.len()).then_some(end)
}

fn allowed_address(address: &str) -> bool {
    !address.chars().any(|c| c.is_whitespace() || c.is_control())
        && ["http://", "https://", "mailto:"]
            .into_iter()
            .any(|scheme| {
                address.len() > scheme.len()
                    && address
                        .get(..scheme.len())
                        .is_some_and(|start| start.eq_ignore_ascii_case(scheme))
            })
}

/// `[text](address)`: the range of the text, of the address, and the length of the whole.
fn markdown_link(text: &str) -> Option<(Range<usize>, Range<usize>, usize)> {
    let mut depth = 0_u32;
    let mut close = None;
    let mut characters = text.char_indices();
    while let Some((index, character)) = characters.next() {
        match character {
            '\\' => {
                characters.next();
            }
            '[' => depth += 1,
            ']' => {
                depth -= 1;
                if depth == 0 {
                    close = Some(index);
                    break;
                }
            }
            _ => {}
        }
    }
    let close = close?;
    if !text[close + 1..].starts_with('(') {
        return None;
    }
    let start = close + 2;
    let mut open = 0_u32;
    for (index, character) in text[start..].char_indices() {
        match character {
            '(' => open += 1,
            ')' if open > 0 => open -= 1,
            ')' => {
                let address = start..start + index;
                return (close > 1 && allowed_address(&text[address.clone()])).then_some((
                    1..close,
                    address,
                    start + index + 1,
                ));
            }
            c if c.is_whitespace() => return None,
            _ => {}
        }
    }
    None
}

enum Token {
    Node(Inline),
    Delimiter {
        mark: char,
        length: usize,
        opens: bool,
        closes: bool,
    },
}

struct Tokens {
    tokens: Vec<Token>,
}

impl Tokens {
    fn text(&mut self, text: &str) {
        match self.tokens.last_mut() {
            Some(Token::Node(Inline::Text(last))) => last.push_str(text),
            _ => self.tokens.push(Token::Node(Inline::Text(text.to_owned()))),
        }
    }

    /// Text that may span lines.
    fn literal(&mut self, text: &str) {
        for (index, line) in text.split('\n').enumerate() {
            if index > 0 {
                self.node(Inline::LineBreak);
            }
            if !line.is_empty() {
                self.text(line);
            }
        }
    }

    fn node(&mut self, node: Inline) {
        self.tokens.push(Token::Node(node));
    }
}

/// The delimiters of a run of `*` or `_`.
fn delimiters(
    tokens: &mut Tokens,
    mark: char,
    length: usize,
    before: Option<char>,
    after: Option<char>,
) {
    let mut opens = after.is_some_and(|c| !c.is_whitespace());
    let mut closes = before.is_some_and(|c| !c.is_whitespace());
    if mark == '_' {
        opens &= !before.is_some_and(is_word);
        closes &= !after.is_some_and(is_word);
    }
    if length > 3 || !(opens || closes) {
        tokens.text(&mark.to_string().repeat(length));
        return;
    }
    // Three marks open strong then emphasis, and close them the other way round.
    let lengths: &[usize] = match length {
        3 if opens => &[2, 1],
        3 => &[1, 2],
        1 => &[1],
        _ => &[2],
    };
    for &length in lengths {
        tokens.tokens.push(Token::Delimiter {
            mark,
            length,
            opens,
            closes,
        });
    }
}

fn push_merged(nodes: &mut Vec<Inline>, node: Inline) {
    match (nodes.last_mut(), node) {
        (Some(Inline::Text(last)), Inline::Text(text)) => last.push_str(&text),
        (_, node) => nodes.push(node),
    }
}

/// An opened delimiter and what follows it.
type Frame = (Option<(char, usize)>, Vec<Inline>);

/// Pairs the delimiters; those left alone are text.
fn pair(tokens: Vec<Token>) -> Vec<Inline> {
    let mut frames: Vec<Frame> = vec![(None, Vec::new())];
    // How many frames of each delimiter are open, to search them only when one is.
    let mut open = [0_usize; 4];
    let slot = |mark: char, length: usize| usize::from(mark == '_') * 2 + length - 1;
    let abandon = |frames: &mut Vec<Frame>| {
        let (delimiter, children) = frames.pop()?;
        let (_, parent) = frames.last_mut()?;
        if let Some((mark, length)) = delimiter {
            push_merged(parent, Inline::Text(mark.to_string().repeat(length)));
        }
        for child in children {
            push_merged(parent, child);
        }
        delimiter
    };
    for token in tokens {
        match token {
            Token::Node(node) => {
                if let Some((_, nodes)) = frames.last_mut() {
                    push_merged(nodes, node);
                }
            }
            Token::Delimiter {
                mark,
                length,
                opens,
                closes,
            } => {
                if closes && open[slot(mark, length)] > 0 {
                    while frames
                        .last()
                        .is_some_and(|frame| frame.0 != Some((mark, length)))
                    {
                        if let Some((mark, length)) = abandon(&mut frames) {
                            open[slot(mark, length)] -= 1;
                        }
                    }
                    if let Some((_, children)) = frames.pop()
                        && let Some((_, parent)) = frames.last_mut()
                    {
                        open[slot(mark, length)] -= 1;
                        parent.push(if length == 2 {
                            Inline::Strong(children)
                        } else {
                            Inline::Emphasis(children)
                        });
                    }
                } else if opens && frames.len() < 16 {
                    open[slot(mark, length)] += 1;
                    frames.push((Some((mark, length)), Vec::new()));
                } else if let Some((_, nodes)) = frames.last_mut() {
                    push_merged(nodes, Inline::Text(mark.to_string().repeat(length)));
                }
            }
        }
    }
    while frames.len() > 1 {
        abandon(&mut frames);
    }
    frames.pop().map_or_default(|(_, nodes)| nodes)
}

/// Finds the runs of backticks of a text, to know whether a code span closes.
fn backtick_runs(text: &str) -> Vec<(usize, usize)> {
    let mut runs: Vec<(usize, usize)> = Vec::new();
    for (index, _) in text.match_indices('`') {
        match runs.last_mut() {
            Some((start, length)) if *start + *length == index => *length += 1,
            _ => runs.push((index, 1)),
        }
    }
    runs
}

/// The link that `text`, at `start` of `raw`, begins with, and its length.
fn link(raw: &str, text: &str, start: usize) -> Option<(Reference, usize)> {
    let (path_end, label_end, length) = brackets(text)?;
    let path = start + 2..start + path_end;
    let reference = Reference {
        form: Form::Link,
        span: start..start + length,
        label: label_end.map(|end| start + path_end + 1..start + end),
        segments: segments(&raw[path.clone()]),
        path,
    };
    Some((reference, length))
}

/// The tag that `text`, at `start` of `raw`, begins with, and its length.
fn tag(raw: &str, text: &str, start: usize) -> Option<(Reference, usize)> {
    let after = text.strip_prefix('#')?;
    let (path, label, length) = if after.starts_with("[[") {
        let (path_end, label_end, length) = brackets(after)?;
        (start + 3..start + 1 + path_end, label_end, 1 + length)
    } else {
        may_precede_tag(raw[..start].chars().next_back()).then_some(())?;
        let length = plain_tag_length(after)?;
        (start + 1..start + 1 + length, None, 1 + length)
    };
    // A tag is not shown, so it cannot have a label.
    let segments = label
        .is_none()
        .then(|| segments(&raw[path.clone()]))
        .flatten();
    let reference = Reference {
        form: Form::Tag,
        span: start..start + length,
        label: None,
        segments,
        path,
    };
    Some((reference, length))
}

struct Scanner<'a, 'b> {
    raw: &'a str,
    /// Absent inside the text of a web link, where refs are not read.
    references: Option<&'b mut Vec<Reference>>,
}

impl Scanner<'_, '_> {
    /// Reads a ref starting at `start`, if one does. Returns its length.
    fn reference(
        &mut self,
        range: &Range<usize>,
        start: usize,
        tokens: &mut Tokens,
    ) -> Option<usize> {
        let references = self.references.as_deref_mut()?;
        let text = &self.raw[start..range.end];
        let (reference, length) = if text.starts_with("[[") {
            link(self.raw, text, start)?
        } else {
            tag(self.raw, text, start)?
        };
        tokens.node(Inline::Reference(references.len()));
        references.push(reference);
        Some(length)
    }

    fn scan(&mut self, range: Range<usize>) -> Vec<Inline> {
        let text = &self.raw[range.clone()];
        let runs = backtick_runs(text);
        // For each run, the next one of the same length.
        let mut next_of_length = std::collections::HashMap::new();
        let mut closing = vec![None; runs.len()];
        for (index, &(_, length)) in runs.iter().enumerate().rev() {
            closing[index] = next_of_length.insert(length, index);
        }
        let mut run = 0;
        let mut tokens = Tokens { tokens: Vec::new() };
        let mut position = 0;
        // Where to stop looking for the end of a bracket, to stay fast on hostile texts.
        let mut links_left = 1000_u32;
        while let Some(character) = text[position..].chars().next() {
            let rest = &text[position..];
            let previous = text[..position].chars().next_back();
            let mut length = character.len_utf8();
            match character {
                '\\' => match rest[1..].chars().next() {
                    Some(next) if next.is_ascii_punctuation() => {
                        tokens.text(&next.to_string());
                        length = 2;
                    }
                    Some('\n') => {}
                    _ => tokens.text("\\"),
                },
                '\n' => tokens.node(Inline::LineBreak),
                '`' => {
                    while run < runs.len() && runs[run].0 < position {
                        run += 1;
                    }
                    length = rest.len() - rest.trim_start_matches('`').len();
                    let span = runs
                        .get(run)
                        .filter(|(start, found)| *start == position && *found == length)
                        .and_then(|_| closing[run]);
                    if let Some(end) = span {
                        length = runs[end].0 + runs[end].1 - position;
                        run = end + 1;
                    }
                    tokens.literal(&rest[..length]);
                }
                '[' | '#' => {
                    if let Some(read) = self.reference(&range, range.start + position, &mut tokens)
                    {
                        length = read;
                    } else if character == '['
                        && self.references.is_some()
                        && links_left > 0
                        && let Some((label, address, whole)) = markdown_link(rest)
                    {
                        let start = range.start + position;
                        let children = Scanner {
                            raw: self.raw,
                            references: None,
                        }
                        .scan(start + label.start..start + label.end);
                        tokens.node(Inline::WebLink {
                            address: rest[address].to_owned(),
                            children,
                        });
                        length = whole;
                    } else {
                        if character == '[' {
                            links_left = links_left.saturating_sub(1);
                        }
                        tokens.text(&rest[..length]);
                    }
                }
                '<' => {
                    let address = rest[1..]
                        .find(['>', '<', ' ', '\n'])
                        .filter(|&end| rest[1 + end..].starts_with('>'))
                        .map(|end| &rest[1..=end])
                        .filter(|address| allowed_address(address));
                    match address {
                        Some(address) if self.references.is_some() => {
                            length = address.len() + 2;
                            tokens.node(web_address(address));
                        }
                        _ => tokens.text("<"),
                    }
                }
                'h' | 'H' if self.references.is_some() && !previous.is_some_and(is_word) => {
                    match bare_address(rest) {
                        Some(end) => {
                            length = end;
                            tokens.node(web_address(&rest[..end]));
                        }
                        None => tokens.text(&rest[..length]),
                    }
                }
                '*' | '_' => {
                    length = rest.len() - rest.trim_start_matches(character).len();
                    let after = rest[length..].chars().next();
                    delimiters(&mut tokens, character, length, previous, after);
                }
                _ => tokens.text(&rest[..length]),
            }
            position += length;
        }
        pair(tokens.tokens)
    }
}

fn web_address(address: &str) -> Inline {
    Inline::WebLink {
        address: address.to_owned(),
        children: vec![Inline::Text(address.to_owned())],
    }
}

pub(super) fn parse(
    raw: &str,
    range: Range<usize>,
    references: &mut Vec<Reference>,
) -> Vec<Inline> {
    Scanner {
        raw,
        references: Some(references),
    }
    .scan(range)
}
