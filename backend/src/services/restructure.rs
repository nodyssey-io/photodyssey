//! Changing the tree of refs: moving, merging and deleting, with every text that mentions
//! what changed written again. All in one transaction.

use std::collections::{HashMap, HashSet};

use jiff::Timestamp;
use sqlx::SqliteConnection;

use super::texts::{Change, distinct, stored_meanings, written};
use crate::domain::{Catalog, RefNumber, name_key};
use crate::markup::{self, Document};
use crate::storage::refs::{
    bump_revision, mentions_of, move_attachments, pass_on_cover, place_ref, rebuild_closure,
    recount, release_name, remove_ref, save_mention, set_aliases,
};
use crate::storage::{Mention, StorageError, TextOwner};

/// A stored text as it was before the change, and what its references stood for.
pub(super) struct Text {
    pub owner: TextOwner,
    pub raw: String,
    /// The text as stored, to tell whether it changes.
    stored: String,
    mentioned: Vec<RefNumber>,
    pub document: Document,
    pub meant: Vec<Option<RefNumber>>,
    /// Typed now: every reference is written in full, and it is saved whatever it says.
    pub typed: bool,
}

pub(super) struct Restructure<'a> {
    connection: &'a mut SqliteConnection,
    /// The tree as it was.
    old: &'a Catalog,
    /// The tree as it is becoming.
    pub catalog: Catalog,
    pub texts: HashMap<TextOwner, Text>,
    /// The refs whose path may change.
    affected: HashSet<RefNumber>,
    /// What replaces a removed ref, if anything does.
    redirect: HashMap<RefNumber, Option<RefNumber>>,
    now: Timestamp,
}

fn text(catalog: &Catalog, mention: Mention) -> Text {
    let document = markup::parse(&mention.text);
    let meant = stored_meanings(catalog, &document, &mention.refs);
    Text {
        owner: mention.owner,
        stored: mention.text.clone(),
        raw: mention.text,
        mentioned: distinct(mention.refs),
        document,
        meant,
        typed: false,
    }
}

impl<'a> Restructure<'a> {
    /// Reads what mentions the refs of `affected`, and the texts of `described`, before
    /// anything changes. `catalog` may already hold refs that the change created.
    pub(super) async fn begin(
        connection: &'a mut SqliteConnection,
        old: &'a Catalog,
        affected: &[RefNumber],
        described: &[RefNumber],
        now: Timestamp,
    ) -> Result<Restructure<'a>, StorageError> {
        let texts = mentions_of(connection, affected, described)
            .await?
            .into_iter()
            .map(|mention| (mention.owner.clone(), text(old, mention)))
            .collect();
        Ok(Self {
            connection,
            old,
            catalog: old.clone(),
            texts,
            affected: affected.iter().copied().collect(),
            redirect: HashMap::new(),
            now,
        })
    }

    pub(super) fn connection(&mut self) -> &mut SqliteConnection {
        self.connection
    }

    /// Records where a ref now is, and its name and type.
    pub(super) async fn place(&mut self, number: RefNumber) -> Result<(), StorageError> {
        if let Some(node) = self.catalog.node(number) {
            place_ref(self.connection, node).await?;
        }
        Ok(())
    }

    async fn move_under(
        &mut self,
        number: RefNumber,
        parent: Option<RefNumber>,
    ) -> Result<(), StorageError> {
        if let Some(mut node) = self.catalog.remove(number) {
            node.parent = parent;
            self.catalog.insert(node);
        }
        self.place(number).await
    }

    /// Moves the children of a ref under another parent, merging those that find a ref of
    /// the same name there. `leaving` are the refs about to be removed, which are none.
    async fn move_children(
        &mut self,
        from: RefNumber,
        to: Option<RefNumber>,
        leaving: &mut Vec<RefNumber>,
    ) -> Result<(), StorageError> {
        for child in self.catalog.children(Some(from)).to_vec() {
            let Some(node) = self.catalog.node(child).cloned() else {
                continue;
            };
            let key = name_key(&node.name);
            let homonym = self.catalog.children(to).iter().copied().find(|other| {
                *other != child
                    && !leaving.contains(other)
                    && self.catalog.node(*other).is_some_and(|found| {
                        found.ref_type == node.ref_type && name_key(&found.name) == key
                    })
            });
            match homonym {
                Some(homonym) => Box::pin(self.merge(child, homonym, leaving)).await?,
                None => self.move_under(child, to).await?,
            }
        }
        Ok(())
    }

    /// Moves everything of `source` to `target`, whose names then include those of the
    /// source.
    pub(super) async fn merge(
        &mut self,
        source: RefNumber,
        target: RefNumber,
        leaving: &mut Vec<RefNumber>,
    ) -> Result<(), StorageError> {
        leaving.push(source);
        release_name(self.connection, source).await?;
        move_attachments(self.connection, source, target).await?;
        pass_on_cover(self.connection, source, target).await?;
        self.move_children(source, Some(target), leaving).await?;

        let Some(source_node) = self.catalog.node(source).cloned() else {
            return Ok(());
        };
        if let Some(mut node) = self.catalog.remove(target) {
            let mut known: HashSet<String> = std::iter::once(&node.name)
                .chain(&node.aliases)
                .map(|name| name_key(name))
                .collect();
            for name in std::iter::once(source_node.name).chain(source_node.aliases) {
                if known.insert(name_key(&name)) {
                    node.aliases.push(name);
                }
            }
            set_aliases(self.connection, target, &node.aliases).await?;
            self.catalog.insert(node);
        }
        self.append_description(source, target);
        bump_revision(self.connection, target).await?;

        remove_ref(self.connection, source).await?;
        self.catalog.remove(source);
        self.redirect.insert(source, Some(target));
        Ok(())
    }

    fn append_description(&mut self, source: RefNumber, target: RefNumber) {
        let Some(moved) = self.texts.remove(&TextOwner::Description(source)) else {
            return;
        };
        if moved.raw.is_empty() {
            return;
        }
        let owner = TextOwner::Description(target);
        let Some(kept) = self.texts.get_mut(&owner) else {
            return;
        };
        if kept.raw.is_empty() {
            kept.raw = moved.raw;
        } else {
            kept.raw.push_str("\n\n");
            kept.raw.push_str(&moved.raw);
        }
        kept.document = markup::parse(&kept.raw);
        // Paragraphs are read apart: the references of both stay what they were.
        kept.meant.extend(moved.meant);
        kept.meant.resize(kept.document.references.len(), None);
    }

    /// Removes a ref, whose children go up to its parent.
    pub(super) async fn delete(&mut self, number: RefNumber) -> Result<(), StorageError> {
        let parent = self.catalog.node(number).and_then(|node| node.parent);
        let mut leaving = vec![number];
        release_name(self.connection, number).await?;
        self.move_children(number, parent, &mut leaving).await?;
        remove_ref(self.connection, number).await?;
        self.catalog.remove(number);
        self.redirect.insert(number, None);
        self.texts.remove(&TextOwner::Description(number));
        Ok(())
    }

    fn follow(&self, mut number: RefNumber) -> Option<RefNumber> {
        // Each step leads to a ref removed later, so this ends.
        while let Some(&next) = self.redirect.get(&number) {
            number = next?;
        }
        Some(number)
    }

    /// Brings the closure, the counts and the texts up to date.
    pub(super) async fn finish(mut self) -> Result<Catalog, StorageError> {
        let survivors: Vec<RefNumber> = self
            .affected
            .iter()
            .copied()
            .filter(|&number| self.catalog.node(number).is_some())
            .collect();
        rebuild_closure(self.connection, &self.catalog, &survivors).await?;
        let mut counted: HashSet<RefNumber> = HashSet::new();
        for &number in &self.affected {
            counted.extend(self.old.chain(number).iter().map(|node| node.number));
            counted.extend(self.catalog.chain(number).iter().map(|node| node.number));
        }
        counted.extend(self.redirect.values().flatten());
        for &number in self.redirect.values().flatten() {
            counted.extend(self.catalog.chain(number).iter().map(|node| node.number));
        }
        let counted: Vec<RefNumber> = counted
            .into_iter()
            .filter(|&number| self.catalog.node(number).is_some())
            .collect();
        recount(self.connection, &counted).await?;

        for (_, text) in std::mem::take(&mut self.texts) {
            let rewritten = written(&text.raw, &text.document, |index| {
                let Some(number) = text.meant[index] else {
                    return Change::Keep;
                };
                match self.follow(number) {
                    Some(target)
                        if text.typed || target != number || self.affected.contains(&number) =>
                    {
                        Change::Path(self.catalog.segments(target))
                    }
                    Some(_) => Change::Keep,
                    None => Change::Delete(
                        self.old
                            .node(number)
                            .map_or_default(|node| node.name.clone()),
                    ),
                }
            });
            // A text left with nothing but blanks is empty.
            let rewritten = if rewritten.trim().is_empty() {
                String::new()
            } else {
                rewritten
            };
            let refs = distinct(
                text.meant
                    .iter()
                    .flatten()
                    .filter_map(|&number| self.follow(number)),
            );
            let changed = rewritten != text.stored;
            if changed || text.typed || refs != text.mentioned {
                let mention = Mention {
                    owner: text.owner,
                    text: rewritten,
                    refs,
                };
                save_mention(self.connection, &mention, changed, self.now).await?;
            }
        }
        Ok(self.catalog)
    }
}

impl Text {
    /// A description as it was just typed, to replace the stored one.
    pub(super) fn typed(
        owner: TextOwner,
        raw: String,
        stored: String,
        document: Document,
        meant: Vec<Option<RefNumber>>,
    ) -> Self {
        Self {
            owner,
            raw,
            stored,
            mentioned: Vec::new(),
            document,
            meant,
            typed: true,
        }
    }
}
