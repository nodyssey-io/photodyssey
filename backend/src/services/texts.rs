//! What the refs written in a text mean: when it is saved, and when it is shown.

use std::collections::HashSet;

use jiff::Timestamp;
use sqlx::SqliteConnection;

use crate::domain::{Catalog, RefIdentifier, RefNode, RefNumber, Resolution, Segment};
use crate::markup::{self, ContentNode, Document, Form, Shown};
use crate::storage::StorageError;
use crate::storage::refs::insert_ref;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ancestor {
    pub identifier: RefIdentifier,
    pub ref_type: String,
    pub name: String,
}

/// What shows a ref wherever it appears.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Label {
    pub identifier: RefIdentifier,
    pub ref_type: String,
    pub name: String,
    /// From the root to the direct parent.
    pub ancestors: Vec<Ancestor>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IssueCode {
    UnknownRefType,
    AmbiguousRef,
    MalformedRef,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Issue {
    /// Offsets in UTF-16 units of the text.
    pub start: u32,
    pub end: u32,
    pub code: IssueCode,
    pub candidates: Vec<Label>,
}

/// A text ready to be shown.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Annotated {
    pub raw: String,
    pub content: Vec<ContentNode<Label>>,
    pub tags: Vec<Label>,
    pub issues: Vec<Issue>,
}

pub(super) fn label(catalog: &Catalog, number: RefNumber) -> Option<Label> {
    let mut chain = catalog.chain(number);
    let node = chain.pop()?;
    Some(Label {
        identifier: node.identifier,
        ref_type: node.ref_type.clone(),
        name: node.name.clone(),
        ancestors: chain
            .into_iter()
            .map(|node| Ancestor {
                identifier: node.identifier,
                ref_type: node.ref_type.clone(),
                name: node.name.clone(),
            })
            .collect(),
    })
}

/// A typed text and what each of its references means. Refs to be created have negative
/// numbers until they are.
pub(super) struct Draft {
    pub raw: String,
    pub document: Document,
    /// One for each reference of the document.
    pub resolved: Vec<Option<RefNumber>>,
    issues: Vec<(usize, IssueCode, Vec<RefNumber>)>,
    /// Refs to create, parents first.
    pub pending: Vec<RefNumber>,
}

/// Reads a typed text, adding to `catalog` the refs that it would create.
pub(super) fn analyse(catalog: &mut Catalog, raw: &str) -> Draft {
    let document = markup::parse(raw);
    let mut pending = Vec::new();
    let mut issues = Vec::new();
    let resolved = document
        .references
        .iter()
        .enumerate()
        .map(|(index, reference)| {
            let Some(segments) = &reference.segments else {
                issues.push((index, IssueCode::MalformedRef, Vec::new()));
                return None;
            };
            match catalog.resolve(segments) {
                Resolution::Found(number) => Some(number),
                Resolution::Ambiguous(candidates) => {
                    issues.push((index, IssueCode::AmbiguousRef, candidates));
                    None
                }
                Resolution::UnknownType => {
                    issues.push((index, IssueCode::UnknownRefType, Vec::new()));
                    None
                }
                Resolution::Create { mut parent, rest } => {
                    for Segment { ref_type, name } in rest {
                        let number =
                            RefNumber(-i64::try_from(pending.len()).unwrap_or(i64::MAX) - 1);
                        catalog.insert(RefNode {
                            number,
                            identifier: RefIdentifier::random(),
                            ref_type,
                            name,
                            parent,
                            aliases: Vec::new(),
                        });
                        pending.push(number);
                        parent = Some(number);
                    }
                    parent
                }
            }
        })
        .collect();
    Draft {
        raw: raw.to_owned(),
        document,
        resolved,
        issues,
        pending,
    }
}

/// Creates the refs a draft needs.
pub(super) async fn materialise(
    connection: &mut SqliteConnection,
    catalog: &mut Catalog,
    draft: &mut Draft,
    now: Timestamp,
) -> Result<(), StorageError> {
    for &pending in &draft.pending {
        let Some(node) = catalog.remove(pending) else {
            continue;
        };
        let created = insert_ref(connection, &node.ref_type, &node.name, node.parent, now).await?;
        let number = created.number;
        catalog.insert(created);
        for child in catalog.children(Some(pending)).to_vec() {
            if let Some(mut node) = catalog.remove(child) {
                node.parent = Some(number);
                catalog.insert(node);
            }
        }
        for resolved in &mut draft.resolved {
            if *resolved == Some(pending) {
                *resolved = Some(number);
            }
        }
    }
    draft.pending.clear();
    Ok(())
}

/// What to do with one reference of a text being written again.
pub(super) enum Change {
    Keep,
    Path(Vec<Segment>),
    /// Its ref was deleted: a link becomes plain text, a tag goes away.
    Delete(String),
}

/// The text with its references changed, every other byte as it was.
pub(super) fn written(raw: &str, document: &Document, change: impl Fn(usize) -> Change) -> String {
    let edits: Vec<_> = document
        .references
        .iter()
        .enumerate()
        .filter_map(|(index, reference)| match (change(index), reference.form) {
            (Change::Keep, _) => None,
            (Change::Path(segments), Form::Link) => {
                Some((reference.path.clone(), markup::write_path(&segments)))
            }
            (Change::Path(segments), Form::Tag) => Some((
                reference.span.clone(),
                markup::tag_text(
                    &segments,
                    &raw[..reference.span.start],
                    &raw[reference.span.end..],
                ),
            )),
            (Change::Delete(name), Form::Link) => {
                let plain = reference
                    .label
                    .clone()
                    .filter(|label| !label.is_empty())
                    .map_or_else(|| markup::plain_name(&name), |label| raw[label].to_owned());
                Some((reference.span.clone(), plain))
            }
            (Change::Delete(_), Form::Tag) => Some((reference.span.clone(), String::new())),
        })
        .collect();
    markup::rewrite(raw, &edits)
}

pub(super) fn distinct(numbers: impl IntoIterator<Item = RefNumber>) -> Vec<RefNumber> {
    let mut found: Vec<RefNumber> = numbers.into_iter().collect();
    found.sort_unstable();
    found.dedup();
    found
}

impl Draft {
    /// The text with full canonical paths, and the refs it mentions.
    pub(super) fn canonical(&self, catalog: &Catalog) -> (String, Vec<RefNumber>) {
        let text = written(&self.raw, &self.document, |index| {
            self.resolved[index].map_or(Change::Keep, |number| {
                Change::Path(catalog.segments(number))
            })
        });
        (text, distinct(self.resolved.iter().flatten().copied()))
    }

    /// The draft as shown before anything is saved.
    pub(super) fn preview(&self, catalog: &Catalog) -> Annotated {
        annotated(
            catalog,
            &self.raw,
            &self.document,
            |index| self.resolved[index],
            self.issues.clone(),
        )
    }
}

fn annotated(
    catalog: &Catalog,
    raw: &str,
    document: &Document,
    meant: impl Fn(usize) -> Option<RefNumber>,
    issues: Vec<(usize, IssueCode, Vec<RefNumber>)>,
) -> Annotated {
    let content = markup::render(raw, document, |index| match meant(index) {
        None => Shown::Literal,
        Some(number) if number.0 < 0 => Shown::Pending(
            catalog
                .node(number)
                .map_or_default(|node| node.name.clone()),
        ),
        Some(number) => label(catalog, number).map_or(Shown::Literal, Shown::Ref),
    });
    let mut seen = HashSet::new();
    let tags = document
        .references
        .iter()
        .enumerate()
        .filter(|(_, reference)| reference.form == Form::Tag)
        .filter_map(|(index, _)| meant(index))
        .filter(|number| number.0 >= 0 && seen.insert(*number))
        .filter_map(|number| label(catalog, number))
        .collect();
    let issues = issues
        .into_iter()
        .map(|(index, code, candidates)| {
            let span = &document.references[index].span;
            Issue {
                start: markup::utf16_offset(raw, span.start),
                end: markup::utf16_offset(raw, span.end),
                code,
                candidates: candidates
                    .into_iter()
                    .filter_map(|number| label(catalog, number))
                    .collect(),
            }
        })
        .collect();
    Annotated {
        raw: raw.to_owned(),
        content,
        tags,
        issues,
    }
}

/// The ref that each reference of a stored text stands for: the one at its exact path, if
/// the text is recorded as mentioning it.
pub(super) fn stored_meanings(
    catalog: &Catalog,
    document: &Document,
    mentioned: &[RefNumber],
) -> Vec<Option<RefNumber>> {
    document
        .references
        .iter()
        .map(|reference| {
            reference
                .segments
                .as_ref()
                .and_then(|segments| catalog.exact(segments))
                .filter(|number| mentioned.contains(number))
        })
        .collect()
}

/// A stored text as it is shown.
pub(super) fn show(catalog: &Catalog, raw: &str, mentioned: &[RefNumber]) -> Annotated {
    let document = markup::parse(raw);
    let meanings = stored_meanings(catalog, &document, mentioned);
    let issues = document
        .references
        .iter()
        .enumerate()
        .filter(|(index, _)| meanings[*index].is_none())
        .filter_map(|(index, reference)| {
            let Some(segments) = &reference.segments else {
                return Some((index, IssueCode::MalformedRef, Vec::new()));
            };
            match catalog.resolve(segments) {
                Resolution::UnknownType => Some((index, IssueCode::UnknownRefType, Vec::new())),
                Resolution::Ambiguous(candidates) => {
                    Some((index, IssueCode::AmbiguousRef, candidates))
                }
                Resolution::Found(_) | Resolution::Create { .. } => None,
            }
        })
        .collect();
    annotated(catalog, raw, &document, |index| meanings[index], issues)
}
