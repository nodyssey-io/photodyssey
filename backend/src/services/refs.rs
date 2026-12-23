//! Ref types, refs, their texts, and finding them.

use std::collections::{HashMap, HashSet};

use super::annotations::{AnnotationError, Annotations};
use super::restructure::{Restructure, Text};
use super::texts::{self, Annotated, Label, analyse, label, materialise};
use crate::domain::{
    Catalog, Grouping, MediaIdentifier, MediaSummary, RefIdentifier, RefNumber, RefType,
    RefTypeNames, SortOrder, fold, name_key, ref_name, ref_type_name,
};
use crate::storage::refs::{
    bump_revision, description_refs, insert_ref, insert_ref_type, mark_used, ref_uses, set_aliases,
    set_cover, set_display, stored_ref,
};
use crate::storage::sharing::linked_refs;
use crate::storage::{NewRefTypeRecord, TextOwner, Transaction};

const DEFAULT_SUGGESTIONS: usize = 20;
const MAXIMUM_SUGGESTIONS: usize = 50;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RefTypeEntry {
    pub ref_type: RefType,
    pub ref_count: u64,
}

#[derive(Debug, Clone)]
pub struct RefEntry {
    pub label: Label,
    /// Distinct items carrying the ref or a descendant.
    pub media_count: u64,
    pub child_count: u64,
    pub aliases: Vec<String>,
    /// The ref or an ancestor has an unexpired share link.
    pub shared: bool,
}

#[derive(Debug, Clone)]
pub struct RefDetail {
    pub entry: RefEntry,
    pub description: Annotated,
    pub revision: i64,
    pub cover: Option<MediaSummary>,
    /// Without a value, the one of the type applies.
    pub sort_order: Option<SortOrder>,
    pub grouping: Option<Grouping>,
}

/// What is chosen for a ref type besides its names.
#[derive(Debug, Clone, Copy)]
pub struct RefTypeStyle<'a> {
    pub icon: &'a str,
    pub color: &'a str,
    pub sort_order: SortOrder,
    pub grouping: Grouping,
}

#[derive(Debug, Clone)]
pub struct Suggestion {
    pub entry: RefEntry,
    pub matched_alias: Option<String>,
}

#[derive(Debug, Clone)]
pub struct PendingRef {
    pub ref_type: String,
    pub name: String,
    /// Types and names, from the root.
    pub ancestors: Vec<(String, String)>,
}

/// Everything about a ref that someone can change.
#[derive(Debug, Clone)]
pub struct RefChange {
    pub revision: i64,
    pub ref_type: String,
    pub name: String,
    pub parent: Option<RefIdentifier>,
    pub aliases: Vec<String>,
    pub description: String,
    pub cover: Option<MediaIdentifier>,
}

fn entry(
    catalog: &Catalog,
    number: RefNumber,
    uses: &HashMap<RefNumber, (u64, Option<i64>)>,
    linked: &HashSet<RefNumber>,
) -> Option<RefEntry> {
    let node = catalog.node(number)?;
    Some(RefEntry {
        label: label(catalog, number)?,
        media_count: uses.get(&number).map_or(0, |found| found.0),
        child_count: catalog.children(Some(number)).len() as u64,
        aliases: node.aliases.clone(),
        shared: !linked.is_empty()
            && catalog
                .chain(number)
                .iter()
                .any(|node| linked.contains(&node.number)),
    })
}

pub(super) fn number_of(
    catalog: &Catalog,
    identifier: RefIdentifier,
) -> Result<RefNumber, AnnotationError> {
    catalog
        .number_of(identifier)
        .ok_or(AnnotationError::NotFound)
}

fn type_key<'a>(catalog: &'a Catalog, key: &str) -> Result<&'a RefType, AnnotationError> {
    catalog
        .types()
        .iter()
        .find(|ref_type| ref_type.key == key)
        .ok_or(AnnotationError::NotFound)
}

fn translations(names: &RefTypeNames) -> Result<RefTypeNames, AnnotationError> {
    let name = |name: &Option<String>| match name.as_deref().map(str::trim) {
        None | Some("") => Ok(None),
        Some(name) => ref_type_name(name)
            .map(Some)
            .ok_or(AnnotationError::InvalidName),
    };
    Ok(RefTypeNames {
        en: name(&names.en)?,
        fr: name(&names.fr)?,
    })
}

/// How well a name answers a search, the smaller the better.
fn rank(folded: &str, sought: &str) -> Option<u8> {
    if folded == sought {
        Some(0)
    } else if folded.starts_with(sought) {
        Some(1)
    } else if folded.match_indices(sought).any(|(index, _)| {
        folded[..index]
            .chars()
            .next_back()
            .is_some_and(|before| !before.is_alphanumeric())
    }) {
        Some(2)
    } else {
        folded.contains(sought).then_some(3)
    }
}

/// The rank given to what only matches through the name of a parent.
const PARENT_RANK: u8 = 4;

/// `type/start`, when the part before the last slash ends with a type.
fn typed_search<'a>(catalog: &Catalog, text: &'a str) -> Option<(String, &'a str)> {
    let (before, start) = text.rsplit_once('/')?;
    let name = before.rsplit_once('/').map_or(before, |(_, name)| name);
    catalog
        .type_named(name)
        .map(|ref_type| (ref_type.key.clone(), start))
}

struct Match {
    number: RefNumber,
    rank: u8,
    alias: Option<String>,
}

fn matches(catalog: &Catalog, text: &str) -> Vec<Match> {
    let (ref_type, text) = typed_search(catalog, text)
        .map_or((None, text), |(ref_type, start)| (Some(ref_type), start));
    let sought = fold(
        text.split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .as_str(),
    );
    let mut folded: HashMap<RefNumber, String> = HashMap::new();
    catalog
        .nodes()
        .filter(|node| ref_type.as_ref().is_none_or(|key| node.ref_type == *key))
        .filter_map(|node| {
            if sought.is_empty() {
                return Some(Match {
                    number: node.number,
                    rank: 0,
                    alias: None,
                });
            }
            let mut best = rank(&fold(&node.name), &sought).map(|rank| (rank, None));
            for alias in &node.aliases {
                if let Some(found) = rank(&fold(alias), &sought)
                    && best.as_ref().is_none_or(|(rank, _)| found < *rank)
                {
                    best = Some((found, Some(alias.clone())));
                }
            }
            if best.is_none() {
                let chain = catalog.chain(node.number);
                let under = chain[..chain.len().saturating_sub(1)].iter().any(|parent| {
                    folded
                        .entry(parent.number)
                        .or_insert_with(|| fold(&parent.name))
                        .contains(&sought)
                });
                best = under.then_some((PARENT_RANK, None));
            }
            best.map(|(rank, alias)| Match {
                number: node.number,
                rank,
                alias,
            })
        })
        .collect()
}

impl Annotations {
    pub async fn ref_types(&self) -> Result<Vec<RefTypeEntry>, AnnotationError> {
        let mut transaction = self.database.read().await?;
        let catalog = self.database.catalog(&mut transaction).await?;
        Ok(type_entries(&catalog))
    }

    pub async fn create_ref_type(
        &self,
        key: &str,
        names: &RefTypeNames,
        style: RefTypeStyle<'_>,
    ) -> Result<RefTypeEntry, AnnotationError> {
        let key = ref_type_name(key).ok_or(AnnotationError::InvalidName)?;
        let names = translations(names)?;
        let mut transaction = self.database.write().await?;
        let catalog = self.database.catalog(&mut transaction).await?;
        let taken = [Some(&key), names.en.as_ref(), names.fr.as_ref()]
            .into_iter()
            .flatten()
            .any(|name| catalog.type_named(name).is_some());
        if taken {
            return Err(AnnotationError::TypeExists);
        }
        let record = NewRefTypeRecord {
            key: &key,
            names: &names,
            icon: style.icon,
            color: style.color,
            sort_order: style.sort_order,
            grouping: style.grouping,
        };
        insert_ref_type(&mut transaction, &record).await?;
        self.commit_type(transaction, &key).await
    }

    async fn commit_type(
        &self,
        mut transaction: Transaction,
        key: &str,
    ) -> Result<RefTypeEntry, AnnotationError> {
        let catalog = self.database.catalog(&mut transaction).await?;
        transaction.commit().await?;
        type_entries(&catalog)
            .into_iter()
            .find(|entry| entry.ref_type.key == key)
            .ok_or(AnnotationError::NotFound)
    }

    /// The names of a built-in type stay as they are.
    pub async fn update_ref_type(
        &self,
        key: &str,
        names: &RefTypeNames,
        style: RefTypeStyle<'_>,
        visible_to_guests: bool,
    ) -> Result<RefTypeEntry, AnnotationError> {
        let mut transaction = self.database.write().await?;
        let catalog = self.database.catalog(&mut transaction).await?;
        let mut ref_type = type_key(&catalog, key)?.clone();
        if !ref_type.built_in {
            let names = translations(names)?;
            let taken = [names.en.as_ref(), names.fr.as_ref()]
                .into_iter()
                .flatten()
                .any(|name| {
                    catalog
                        .type_named(name)
                        .is_some_and(|other| other.key != key)
                });
            if taken {
                return Err(AnnotationError::TypeExists);
            }
            ref_type.names = names;
        }
        style.icon.clone_into(&mut ref_type.icon);
        style.color.clone_into(&mut ref_type.color);
        ref_type.sort_order = style.sort_order;
        ref_type.grouping = style.grouping;
        ref_type.visible_to_guests = visible_to_guests;
        crate::storage::refs::update_ref_type(&mut transaction, &ref_type).await?;
        self.commit_type(transaction, key).await
    }

    pub async fn delete_ref_type(&self, key: &str) -> Result<(), AnnotationError> {
        let mut transaction = self.database.write().await?;
        let catalog = self.database.catalog(&mut transaction).await?;
        let ref_type = type_key(&catalog, key)?;
        if ref_type.built_in || catalog.nodes().any(|node| node.ref_type == key) {
            return Err(AnnotationError::TypeInUse);
        }
        crate::storage::refs::delete_ref_type(&mut transaction, key).await?;
        transaction.commit().await?;
        Ok(())
    }

    async fn entries(
        &self,
        transaction: &mut Transaction,
        catalog: &Catalog,
        numbers: &[RefNumber],
    ) -> Result<Vec<RefEntry>, AnnotationError> {
        let uses = ref_uses(transaction, numbers).await?;
        let linked = linked_refs(transaction, (self.clock)()).await?;
        Ok(numbers
            .iter()
            .filter_map(|&number| entry(catalog, number, &uses, &linked))
            .collect())
    }

    fn sort_by_name(catalog: &Catalog, numbers: &mut [RefNumber]) {
        numbers.sort_by_cached_key(|&number| {
            (catalog.node(number).map(|node| fold(&node.name)), number)
        });
    }

    /// The refs of a type that have no ancestor of the same type.
    pub async fn refs_of_type(&self, key: &str) -> Result<Vec<RefEntry>, AnnotationError> {
        let mut transaction = self.database.read().await?;
        let catalog = self.database.catalog(&mut transaction).await?;
        type_key(&catalog, key)?;
        let mut numbers: Vec<RefNumber> = catalog
            .nodes()
            .filter(|node| {
                node.ref_type == key && {
                    let chain = catalog.chain(node.number);
                    chain[..chain.len().saturating_sub(1)]
                        .iter()
                        .all(|ancestor| ancestor.ref_type != key)
                }
            })
            .map(|node| node.number)
            .collect();
        Self::sort_by_name(&catalog, &mut numbers);
        self.entries(&mut transaction, &catalog, &numbers).await
    }

    pub async fn ref_children(
        &self,
        identifier: RefIdentifier,
    ) -> Result<Vec<RefEntry>, AnnotationError> {
        let mut transaction = self.database.read().await?;
        let catalog = self.database.catalog(&mut transaction).await?;
        let number = number_of(&catalog, identifier)?;
        let mut numbers = catalog.children(Some(number)).to_vec();
        Self::sort_by_name(&catalog, &mut numbers);
        self.entries(&mut transaction, &catalog, &numbers).await
    }

    async fn detail(
        &self,
        transaction: &mut Transaction,
        catalog: &Catalog,
        number: RefNumber,
    ) -> Result<RefDetail, AnnotationError> {
        let stored = stored_ref(transaction, number)
            .await?
            .ok_or(AnnotationError::NotFound)?;
        let mentioned = description_refs(transaction, number).await?;
        let cover = match &stored.cover {
            Some(cover) => self.database.summary_of(transaction, cover).await?,
            None => None,
        };
        let entry = self
            .entries(transaction, catalog, &[number])
            .await?
            .pop()
            .ok_or(AnnotationError::NotFound)?;
        Ok(RefDetail {
            entry,
            description: texts::show(catalog, &stored.description, &mentioned),
            revision: stored.revision,
            cover,
            sort_order: stored.sort_order,
            grouping: stored.grouping,
        })
    }

    pub async fn ref_detail(
        &self,
        identifier: RefIdentifier,
    ) -> Result<RefDetail, AnnotationError> {
        let mut transaction = self.database.read().await?;
        let catalog = self.database.catalog(&mut transaction).await?;
        let number = number_of(&catalog, identifier)?;
        self.detail(&mut transaction, &catalog, number).await
    }

    /// Chooses how the photos of a ref are shown, or leaves it to its type.
    pub async fn set_ref_display(
        &self,
        identifier: RefIdentifier,
        sort_order: Option<SortOrder>,
        grouping: Option<Grouping>,
    ) -> Result<RefDetail, AnnotationError> {
        let mut transaction = self.database.write().await?;
        let catalog = self.database.catalog(&mut transaction).await?;
        let number = number_of(&catalog, identifier)?;
        set_display(&mut transaction, number, sort_order, grouping).await?;
        self.commit_ref(transaction, number).await
    }

    /// Commits a change of the tree and returns what a ref now is.
    async fn commit_ref(
        &self,
        mut transaction: Transaction,
        number: RefNumber,
    ) -> Result<RefDetail, AnnotationError> {
        let catalog = self.database.catalog(&mut transaction).await?;
        let detail = self.detail(&mut transaction, &catalog, number).await?;
        transaction.commit().await?;
        Ok(detail)
    }

    pub async fn create_ref(
        &self,
        ref_type: &str,
        name: &str,
        parent: Option<RefIdentifier>,
    ) -> Result<RefDetail, AnnotationError> {
        let name = ref_name(name).ok_or(AnnotationError::InvalidName)?;
        let mut transaction = self.database.write().await?;
        let catalog = self.database.catalog(&mut transaction).await?;
        type_key(&catalog, ref_type)?;
        let parent = parent
            .map(|parent| number_of(&catalog, parent))
            .transpose()?;
        if catalog
            .sibling(parent, ref_type, &name, true, None)
            .is_some()
        {
            return Err(AnnotationError::Exists);
        }
        let now = (self.clock)();
        let node = insert_ref(&mut transaction, ref_type, &name, parent, now).await?;
        mark_used(&mut transaction, &[node.number], now).await?;
        self.commit_ref(transaction, node.number).await
    }

    #[allow(clippy::too_many_lines)] // One transaction, read from top to bottom.
    pub async fn update_ref(
        &self,
        identifier: RefIdentifier,
        change: RefChange,
    ) -> Result<RefDetail, AnnotationError> {
        let name = ref_name(&change.name).ok_or(AnnotationError::InvalidName)?;
        let mut aliases: Vec<String> = Vec::new();
        for alias in &change.aliases {
            let alias = ref_name(alias).ok_or(AnnotationError::InvalidName)?;
            let key = name_key(&alias);
            if key != name_key(&name) && aliases.iter().all(|other| name_key(other) != key) {
                aliases.push(alias);
            }
        }
        let now = (self.clock)();
        let mut transaction = self.database.write().await?;
        let catalog = self.database.catalog(&mut transaction).await?;
        let number = number_of(&catalog, identifier)?;
        let node = catalog
            .node(number)
            .cloned()
            .ok_or(AnnotationError::NotFound)?;
        let stored = stored_ref(&mut transaction, number)
            .await?
            .ok_or(AnnotationError::NotFound)?;
        if stored.revision != change.revision {
            return Err(AnnotationError::RevisionConflict);
        }
        type_key(&catalog, &change.ref_type)?;
        let parent = change
            .parent
            .map(|parent| number_of(&catalog, parent))
            .transpose()?;
        if parent.is_some_and(|parent| catalog.subtree(number).contains(&parent)) {
            return Err(AnnotationError::Cycle);
        }
        let moved = node.ref_type != change.ref_type || node.name != name || node.parent != parent;
        if moved
            && catalog
                .sibling(parent, &change.ref_type, &name, true, Some(number))
                .is_some()
        {
            return Err(AnnotationError::Exists);
        }
        let new_alias_taken = aliases
            .iter()
            .filter(|alias| {
                node.aliases
                    .iter()
                    .all(|known| name_key(known) != name_key(alias))
            })
            .any(|alias| {
                catalog
                    .sibling(parent, &change.ref_type, alias, true, Some(number))
                    .is_some()
            });
        if new_alias_taken {
            return Err(AnnotationError::Exists);
        }
        let cover = change.cover.map(|cover| cover.to_string());
        if let Some(cover) = &cover
            && !self.database.media_exists(&mut transaction, cover).await?
        {
            return Err(AnnotationError::NotFound);
        }

        // The text was typed against the tree as it is: it is read before anything moves.
        // A rewritten one may be longer than what can be typed, and stays accepted.
        let text = if change.description == stored.description {
            stored.description.clone()
        } else {
            crate::domain::typed_text(&change.description)?
        };
        let mut with_new = (*catalog).clone();
        let mut draft = analyse(&mut with_new, &text);
        materialise(&mut transaction, &mut with_new, &mut draft, now).await?;
        let before = self.database.catalog(&mut transaction).await?;
        let affected = if moved {
            before.subtree(number)
        } else {
            Vec::new()
        };
        let mut restructure =
            Restructure::begin(&mut transaction, &before, &affected, &[number], now).await?;
        let used = texts::distinct(draft.resolved.iter().flatten().copied());
        mark_used(restructure.connection(), &used, now).await?;
        let owner = TextOwner::Description(number);
        restructure.texts.insert(
            owner.clone(),
            Text::typed(
                owner,
                draft.raw,
                stored.description,
                draft.document,
                draft.resolved,
            ),
        );
        if let Some(mut node) = restructure.catalog.remove(number) {
            node.ref_type = change.ref_type;
            node.name = name;
            node.parent = parent;
            node.aliases = aliases;
            set_aliases(restructure.connection(), number, &node.aliases).await?;
            restructure.catalog.insert(node);
        }
        if moved {
            restructure.place(number).await?;
        }
        set_cover(restructure.connection(), number, cover.as_deref()).await?;
        bump_revision(restructure.connection(), number).await?;
        restructure.finish().await?;
        self.commit_ref(transaction, number).await
    }

    pub async fn delete_ref(&self, identifier: RefIdentifier) -> Result<(), AnnotationError> {
        let now = (self.clock)();
        let mut transaction = self.database.write().await?;
        let catalog = self.database.catalog(&mut transaction).await?;
        let number = number_of(&catalog, identifier)?;
        let parent = catalog.node(number).and_then(|node| node.parent);
        let affected = catalog.subtree(number);
        // Children may merge with refs of the parent: their texts are needed too.
        let described: Vec<RefNumber> = match parent {
            Some(parent) => catalog.subtree(parent),
            None => catalog.nodes().map(|node| node.number).collect(),
        };
        let mut restructure =
            Restructure::begin(&mut transaction, &catalog, &affected, &described, now).await?;
        restructure.delete(number).await?;
        restructure.finish().await?;
        transaction.commit().await?;
        Ok(())
    }

    pub async fn merge_ref(
        &self,
        identifier: RefIdentifier,
        into: RefIdentifier,
    ) -> Result<RefDetail, AnnotationError> {
        let now = (self.clock)();
        let mut transaction = self.database.write().await?;
        let catalog = self.database.catalog(&mut transaction).await?;
        let source = number_of(&catalog, identifier)?;
        let target = number_of(&catalog, into)?;
        let affected = catalog.subtree(source);
        if affected.contains(&target) {
            return Err(AnnotationError::Cycle);
        }
        let mut described = catalog.subtree(target);
        described.extend_from_slice(&affected);
        let mut restructure =
            Restructure::begin(&mut transaction, &catalog, &affected, &described, now).await?;
        restructure.merge(source, target, &mut Vec::new()).await?;
        restructure.finish().await?;
        self.commit_ref(transaction, target).await
    }

    /// The refs whose text mentions this one.
    pub async fn backlinks(
        &self,
        identifier: RefIdentifier,
    ) -> Result<Vec<Label>, AnnotationError> {
        let mut transaction = self.database.read().await?;
        let catalog = self.database.catalog(&mut transaction).await?;
        let number = number_of(&catalog, identifier)?;
        let mut sources = crate::storage::refs::backlinks(&mut transaction, number).await?;
        Self::sort_by_name(&catalog, &mut sources);
        Ok(sources
            .into_iter()
            .filter_map(|source| label(&catalog, source))
            .collect())
    }

    pub async fn suggestions(
        &self,
        text: &str,
        limit: Option<u32>,
    ) -> Result<Vec<Suggestion>, AnnotationError> {
        let limit = limit
            .and_then(|limit| usize::try_from(limit).ok())
            .unwrap_or(DEFAULT_SUGGESTIONS)
            .min(MAXIMUM_SUGGESTIONS);
        let mut transaction = self.database.read().await?;
        let catalog = self.database.catalog(&mut transaction).await?;
        let mut found = matches(&catalog, text.trim());
        let numbers: Vec<RefNumber> = found.iter().map(|one| one.number).collect();
        let carried = ref_uses(&mut transaction, &numbers).await?;
        found.sort_by_cached_key(|one| {
            let (count, used) = carried.get(&one.number).copied().unwrap_or_default();
            (
                one.rank,
                std::cmp::Reverse(used),
                std::cmp::Reverse(count),
                catalog.node(one.number).map(|node| fold(&node.name)),
                one.number,
            )
        });
        let linked = linked_refs(&mut transaction, (self.clock)()).await?;
        Ok(found
            .into_iter()
            .take(limit)
            .filter_map(|one| {
                Some(Suggestion {
                    entry: entry(&catalog, one.number, &carried, &linked)?,
                    matched_alias: one.alias,
                })
            })
            .collect())
    }

    /// What saving a text would give, without saving anything.
    pub async fn preview_text(
        &self,
        text: &str,
    ) -> Result<(Annotated, Vec<PendingRef>), AnnotationError> {
        let text = crate::domain::typed_text(text)?;
        let mut transaction = self.database.read().await?;
        let mut catalog = (*self.database.catalog(&mut transaction).await?).clone();
        let draft = analyse(&mut catalog, &text);
        let mut seen = HashSet::new();
        let pending = draft
            .pending
            .iter()
            .filter(|number| seen.insert(**number))
            .filter_map(|&number| {
                let mut chain = catalog.chain(number);
                let node = chain.pop()?;
                Some(PendingRef {
                    ref_type: node.ref_type.clone(),
                    name: node.name.clone(),
                    ancestors: chain
                        .into_iter()
                        .map(|node| (node.ref_type.clone(), node.name.clone()))
                        .collect(),
                })
            })
            .collect();
        Ok((draft.preview(&catalog), pending))
    }
}

fn type_entries(catalog: &Catalog) -> Vec<RefTypeEntry> {
    let mut counts: HashMap<&str, u64> = HashMap::new();
    for node in catalog.nodes() {
        *counts.entry(node.ref_type.as_str()).or_default() += 1;
    }
    catalog
        .types()
        .iter()
        .map(|ref_type| RefTypeEntry {
            ref_type: ref_type.clone(),
            ref_count: counts.get(ref_type.key.as_str()).copied().unwrap_or(0),
        })
        .collect()
}
