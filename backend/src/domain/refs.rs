//! The tree of refs and their types, and what a written path means.

use std::collections::HashMap;

use super::names::{fold, name_key};
use super::{Grouping, RefIdentifier, RefNumber, SortOrder};

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RefTypeNames {
    pub en: Option<String>,
    pub fr: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RefType {
    pub key: String,
    pub built_in: bool,
    pub names: RefTypeNames,
    pub icon: String,
    pub color: String,
    pub visible_to_guests: bool,
    /// How the photos of its refs are shown, unless a ref says otherwise.
    pub sort_order: SortOrder,
    pub grouping: Grouping,
}

impl RefType {
    /// The key and the translations, all accepted in a path.
    pub fn all_names(&self) -> impl Iterator<Item = &str> {
        [
            Some(self.key.as_str()),
            self.names.en.as_deref(),
            self.names.fr.as_deref(),
        ]
        .into_iter()
        .flatten()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RefNode {
    pub number: RefNumber,
    pub identifier: RefIdentifier,
    /// The key of the type.
    pub ref_type: String,
    pub name: String,
    pub parent: Option<RefNumber>,
    pub aliases: Vec<String>,
}

/// A pair of a path: the name of a type as written, and the name of a ref.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Segment {
    pub ref_type: String,
    pub name: String,
}

/// What a path means.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Resolution {
    Found(RefNumber),
    Ambiguous(Vec<RefNumber>),
    UnknownType,
    /// The refs to create, one under the other, the first under `parent`. Their types are
    /// keys.
    Create {
        parent: Option<RefNumber>,
        rest: Vec<Segment>,
    },
}

/// Every type and ref, indexed to resolve paths.
#[derive(Debug, Clone, Default)]
pub struct Catalog {
    types: Vec<RefType>,
    type_names: HashMap<String, usize>,
    nodes: HashMap<RefNumber, RefNode>,
    identifiers: HashMap<RefIdentifier, RefNumber>,
    /// By the key of the name and of each alias.
    names: HashMap<String, Vec<RefNumber>>,
    children: HashMap<Option<RefNumber>, Vec<RefNumber>>,
}

impl Catalog {
    #[must_use]
    pub fn new(types: Vec<RefType>, nodes: Vec<RefNode>) -> Self {
        let mut catalog = Self::default();
        for ref_type in types {
            catalog.add_type(ref_type);
        }
        for node in nodes {
            catalog.insert(node);
        }
        catalog
    }

    fn add_type(&mut self, ref_type: RefType) {
        let index = self.types.len();
        for name in ref_type.all_names() {
            self.type_names.entry(fold(name)).or_insert(index);
        }
        self.types.push(ref_type);
    }

    #[must_use]
    pub fn types(&self) -> &[RefType] {
        &self.types
    }

    /// The type that a key or a translated name designates, ignoring case and accents.
    #[must_use]
    pub fn type_named(&self, name: &str) -> Option<&RefType> {
        let name = fold(&name.split_whitespace().collect::<Vec<_>>().join(" "));
        self.type_names.get(&name).map(|&index| &self.types[index])
    }

    #[must_use]
    pub fn node(&self, number: RefNumber) -> Option<&RefNode> {
        self.nodes.get(&number)
    }

    #[must_use]
    pub fn number_of(&self, identifier: RefIdentifier) -> Option<RefNumber> {
        self.identifiers.get(&identifier).copied()
    }

    pub fn nodes(&self) -> impl Iterator<Item = &RefNode> {
        self.nodes.values()
    }

    #[must_use]
    pub fn children(&self, parent: Option<RefNumber>) -> &[RefNumber] {
        self.children.get(&parent).map_or(&[], Vec::as_slice)
    }

    fn keys(node: &RefNode) -> Vec<String> {
        let mut keys: Vec<String> = std::iter::once(&node.name)
            .chain(&node.aliases)
            .map(|name| name_key(name))
            .collect();
        keys.sort_unstable();
        keys.dedup();
        keys
    }

    pub fn insert(&mut self, node: RefNode) {
        for key in Self::keys(&node) {
            self.names.entry(key).or_default().push(node.number);
        }
        self.children
            .entry(node.parent)
            .or_default()
            .push(node.number);
        self.identifiers.insert(node.identifier, node.number);
        self.nodes.insert(node.number, node);
    }

    /// Takes a ref out. Its children keep pointing to it until they are moved.
    pub fn remove(&mut self, number: RefNumber) -> Option<RefNode> {
        let node = self.nodes.remove(&number)?;
        for key in Self::keys(&node) {
            if let Some(numbers) = self.names.get_mut(&key) {
                numbers.retain(|&other| other != number);
            }
        }
        if let Some(siblings) = self.children.get_mut(&node.parent) {
            siblings.retain(|&other| other != number);
        }
        self.identifiers.remove(&node.identifier);
        Some(node)
    }

    /// The ref and its ancestors, from the root.
    #[must_use]
    pub fn chain(&self, number: RefNumber) -> Vec<&RefNode> {
        let mut chain = Vec::new();
        let mut next = Some(number);
        while let Some(node) = next.and_then(|number| self.nodes.get(&number)) {
            // A tree has no cycle; a corrupted one must still end.
            if chain.len() > self.nodes.len() {
                break;
            }
            chain.push(node);
            next = node.parent;
        }
        chain.reverse();
        chain
    }

    /// The ref and everything below it.
    #[must_use]
    pub fn subtree(&self, number: RefNumber) -> Vec<RefNumber> {
        let mut found = vec![number];
        let mut next = 0;
        while next < found.len() {
            found.extend_from_slice(self.children(Some(found[next])));
            next += 1;
        }
        found
    }

    /// The canonical path of a ref: keys of the types and main names.
    #[must_use]
    pub fn segments(&self, number: RefNumber) -> Vec<Segment> {
        self.chain(number)
            .into_iter()
            .map(|node| Segment {
                ref_type: node.ref_type.clone(),
                name: node.name.clone(),
            })
            .collect()
    }

    fn matches(node: &RefNode, key: &str, by_alias: bool) -> bool {
        name_key(&node.name) == key
            || by_alias && node.aliases.iter().any(|alias| name_key(alias) == key)
    }

    /// The refs that a path from the root leads to. `path` holds type keys and name keys.
    /// Names are preferred to aliases at every step.
    fn down_from_root(&self, path: &[(&str, String)]) -> Vec<RefNumber> {
        let mut current: Vec<Option<RefNumber>> = vec![None];
        for (ref_type, key) in path {
            // Looked up by name rather than among the children: there can be thousands of
            // refs under one parent, and texts are read again by the ten thousand.
            let named = self.names.get(key).map_or(&[][..], Vec::as_slice);
            let mut next = Vec::new();
            for by_alias in [false, true] {
                for &parent in &current {
                    next.extend(
                        named
                            .iter()
                            .filter(|&&number| {
                                self.nodes.get(&number).is_some_and(|node| {
                                    node.parent == parent
                                        && node.ref_type == *ref_type
                                        && Self::matches(node, key, by_alias)
                                })
                            })
                            .map(|&number| Some(number)),
                    );
                }
                if !next.is_empty() {
                    break;
                }
            }
            current = next;
            if current.is_empty() {
                break;
            }
        }
        current.into_iter().flatten().collect()
    }

    /// The refs whose path ends with the given pairs.
    fn ending_with(&self, path: &[(&str, String)]) -> Vec<RefNumber> {
        let Some((_, last)) = path.last() else {
            return Vec::new();
        };
        let mut found: Vec<RefNumber> =
            self.names
                .get(last)
                .into_iter()
                .flatten()
                .copied()
                .filter(|&number| {
                    let chain = self.chain(number);
                    chain.len() >= path.len()
                        && chain.iter().rev().zip(path.iter().rev()).all(
                            |(node, (ref_type, key))| {
                                node.ref_type == *ref_type && Self::matches(node, key, true)
                            },
                        )
                })
                .collect();
        found.sort_unstable();
        found
    }

    fn keyed<'a>(&'a self, segments: &[Segment]) -> Option<Vec<(&'a str, String)>> {
        segments
            .iter()
            .map(|segment| {
                self.type_named(&segment.ref_type)
                    .map(|ref_type| (ref_type.key.as_str(), name_key(&segment.name)))
            })
            .collect()
    }

    /// The ref at this exact path from the root.
    #[must_use]
    pub fn exact(&self, segments: &[Segment]) -> Option<RefNumber> {
        match self.down_from_root(&self.keyed(segments)?).as_slice() {
            [number] => Some(*number),
            _ => None,
        }
    }

    /// The ref that a path means, or what creating it needs. Names must already be valid.
    #[must_use]
    pub fn resolve(&self, segments: &[Segment]) -> Resolution {
        let Some(path) = self.keyed(segments) else {
            return Resolution::UnknownType;
        };
        let find = |path: &[(&str, String)]| {
            let exact = self.down_from_root(path);
            if exact.is_empty() {
                self.ending_with(path)
            } else {
                exact
            }
        };
        for length in (1..=path.len()).rev() {
            let found = find(&path[..length]);
            let parent = match found.as_slice() {
                [] => continue,
                [number] => *number,
                _ => return Resolution::Ambiguous(found),
            };
            if length == path.len() {
                return Resolution::Found(parent);
            }
            return Self::create(Some(parent), &path[length..], &segments[length..]);
        }
        Self::create(None, &path, segments)
    }

    fn create(
        parent: Option<RefNumber>,
        path: &[(&str, String)],
        segments: &[Segment],
    ) -> Resolution {
        Resolution::Create {
            parent,
            rest: path
                .iter()
                .zip(segments)
                .map(|((ref_type, _), segment)| Segment {
                    ref_type: (*ref_type).to_owned(),
                    name: segment.name.clone(),
                })
                .collect(),
        }
    }

    /// A child of `parent` of this type that has this name, or this alias if asked.
    #[must_use]
    pub fn sibling(
        &self,
        parent: Option<RefNumber>,
        ref_type: &str,
        name: &str,
        by_alias: bool,
        except: Option<RefNumber>,
    ) -> Option<RefNumber> {
        let key = name_key(name);
        self.children(parent).iter().copied().find(|&child| {
            Some(child) != except
                && self.nodes.get(&child).is_some_and(|node| {
                    node.ref_type == ref_type && Self::matches(node, &key, by_alias)
                })
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn catalog() -> Catalog {
        let ref_type = |key: &str, fr: &str| RefType {
            key: key.to_owned(),
            built_in: true,
            names: RefTypeNames {
                en: Some(key.to_owned()),
                fr: Some(fr.to_owned()),
            },
            icon: "tag".to_owned(),
            color: "gray".to_owned(),
            visible_to_guests: true,
            sort_order: SortOrder::Descending,
            grouping: Grouping::Month,
        };
        let node = |number, ref_type: &str, name: &str, parent: Option<i64>| RefNode {
            number: RefNumber(number),
            identifier: RefIdentifier::random(),
            ref_type: ref_type.to_owned(),
            name: name.to_owned(),
            parent: parent.map(RefNumber),
            aliases: Vec::new(),
        };
        Catalog::new(
            vec![ref_type("Country", "Pays"), ref_type("City", "Ville")],
            vec![
                node(1, "Country", "France", None),
                node(2, "City", "Paris", Some(1)),
                node(3, "Country", "USA", None),
                node(4, "City", "Paris", Some(3)),
                node(5, "City", "Lyon", Some(1)),
            ],
        )
    }

    fn path(pairs: &[(&str, &str)]) -> Vec<Segment> {
        pairs
            .iter()
            .map(|(ref_type, name)| Segment {
                ref_type: (*ref_type).to_owned(),
                name: (*name).to_owned(),
            })
            .collect()
    }

    #[test]
    fn paths_resolve_as_the_contract_tells() {
        let catalog = catalog();
        assert_eq!(
            catalog.resolve(&path(&[("pays", "france"), ("ville", "PARIS")])),
            Resolution::Found(RefNumber(2))
        );
        assert_eq!(
            catalog.resolve(&path(&[("City", "Lyon")])),
            Resolution::Found(RefNumber(5))
        );
        assert_eq!(
            catalog.resolve(&path(&[("City", "Paris")])),
            Resolution::Ambiguous(vec![RefNumber(2), RefNumber(4)])
        );
        assert_eq!(
            catalog.resolve(&path(&[("City", "Lyon"), ("City", "Bron")])),
            Resolution::Create {
                parent: Some(RefNumber(5)),
                rest: path(&[("City", "Bron")]),
            }
        );
        assert_eq!(
            catalog.resolve(&path(&[("City", "Oslo")])),
            Resolution::Create {
                parent: None,
                rest: path(&[("City", "Oslo")]),
            }
        );
        assert_eq!(
            catalog.resolve(&path(&[("Planet", "Mars")])),
            Resolution::UnknownType
        );
    }
}
