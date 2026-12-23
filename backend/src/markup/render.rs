//! The tree that clients show, never HTML.

use super::inline::unescape;
use super::{Block, Document, Form, Inline};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ContentNode<L> {
    Paragraph(Vec<ContentNode<L>>),
    Text(String),
    LineBreak,
    Emphasis(Vec<ContentNode<L>>),
    Strong(Vec<ContentNode<L>>),
    List {
        ordered: bool,
        items: Vec<Vec<ContentNode<L>>>,
    },
    WebLink {
        address: String,
        children: Vec<ContentNode<L>>,
    },
    RefLink {
        ref_node: L,
        label: Option<String>,
    },
}

/// How a reference of a document is shown.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Shown<L> {
    /// A link to a ref; a tag is left out of the text.
    Ref(L),
    /// A ref that is still to be created: a link shows this text.
    Pending(String),
    /// An invalid reference, shown as it is written.
    Literal,
}

struct Renderer<'a, L, F> {
    raw: &'a str,
    document: &'a Document,
    shown: F,
    marker: std::marker::PhantomData<L>,
}

/// A node, or the place where a tag was.
enum Piece<L> {
    Node(ContentNode<L>),
    Hidden,
}

impl<L, F: Fn(usize) -> Shown<L>> Renderer<'_, L, F> {
    fn piece(&self, inline: &Inline) -> Piece<L> {
        Piece::Node(match inline {
            Inline::Text(text) => ContentNode::Text(text.clone()),
            Inline::LineBreak => ContentNode::LineBreak,
            Inline::Emphasis(children) => ContentNode::Emphasis(self.nodes(children)),
            Inline::Strong(children) => ContentNode::Strong(self.nodes(children)),
            Inline::WebLink { address, children } => ContentNode::WebLink {
                address: address.clone(),
                children: self.nodes(children),
            },
            Inline::Reference(index) => {
                let reference = &self.document.references[*index];
                let label = reference
                    .label
                    .clone()
                    .map(|range| unescape(&self.raw[range]))
                    .filter(|label| !label.is_empty());
                match ((self.shown)(*index), reference.form) {
                    (Shown::Literal, _) => {
                        ContentNode::Text(self.raw[reference.span.clone()].replace('\n', " "))
                    }
                    (_, Form::Tag) => return Piece::Hidden,
                    (Shown::Ref(ref_node), Form::Link) => ContentNode::RefLink { ref_node, label },
                    (Shown::Pending(name), Form::Link) => ContentNode::Text(label.unwrap_or(name)),
                }
            }
        })
    }

    /// The nodes of an inline run, with the spaces that hidden tags leave cleaned up.
    fn nodes(&self, inlines: &[Inline]) -> Vec<ContentNode<L>> {
        let mut lines: Vec<Vec<ContentNode<L>>> = vec![Vec::new()];
        let mut hidden = false;
        for inline in inlines {
            let Some(line) = lines.last_mut() else {
                break;
            };
            match self.piece(inline) {
                Piece::Hidden => hidden = true,
                Piece::Node(ContentNode::LineBreak) => {
                    hidden = false;
                    lines.push(Vec::new());
                }
                Piece::Node(ContentNode::Text(mut text)) => {
                    let spaced = match line.last() {
                        None => true,
                        Some(ContentNode::Text(last)) => last.ends_with([' ', '\t']),
                        Some(_) => false,
                    };
                    if hidden && spaced {
                        text = text.trim_start_matches([' ', '\t']).into();
                    }
                    hidden = false;
                    match line.last_mut() {
                        _ if text.is_empty() => {}
                        Some(ContentNode::Text(last)) => last.push_str(&text),
                        _ => line.push(ContentNode::Text(text)),
                    }
                }
                Piece::Node(node) => {
                    hidden = false;
                    line.push(node);
                }
            }
        }
        let count = lines.len();
        let mut nodes = Vec::new();
        for (index, mut line) in lines.into_iter().enumerate() {
            // Spaces around line breaks are not content.
            if index + 1 < count || hidden {
                trim(&mut line, false);
            }
            if index > 0 {
                trim(&mut line, true);
            }
            if line.is_empty() {
                continue;
            }
            if !nodes.is_empty() {
                nodes.push(ContentNode::LineBreak);
            }
            nodes.append(&mut line);
        }
        nodes
    }
}

fn trim<L>(line: &mut Vec<ContentNode<L>>, start: bool) {
    let index = if start {
        0
    } else {
        line.len().saturating_sub(1)
    };
    if let Some(ContentNode::Text(text)) = line.get_mut(index) {
        *text = if start {
            text.trim_start_matches([' ', '\t']).to_owned()
        } else {
            text.trim_end_matches([' ', '\t']).to_owned()
        };
        if text.is_empty() {
            line.remove(index);
        }
    }
}

/// The content of a parsed text.
pub fn render<L>(
    raw: &str,
    document: &Document,
    shown: impl Fn(usize) -> Shown<L>,
) -> Vec<ContentNode<L>> {
    let renderer = Renderer {
        raw,
        document,
        shown,
        marker: std::marker::PhantomData,
    };
    document
        .blocks
        .iter()
        .filter_map(|block| match block {
            Block::Paragraph(inlines) => {
                let children = renderer.nodes(inlines);
                (!children.is_empty()).then_some(ContentNode::Paragraph(children))
            }
            Block::List { ordered, items } => {
                let items: Vec<_> = items
                    .iter()
                    .map(|item| renderer.nodes(item))
                    .filter(|item| !item.is_empty())
                    .collect();
                (!items.is_empty()).then_some(ContentNode::List {
                    ordered: *ordered,
                    items,
                })
            }
        })
        .collect()
}
