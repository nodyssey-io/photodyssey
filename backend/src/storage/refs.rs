//! Ref types, the tree of refs and what their texts mention.

use std::collections::HashMap;
use std::sync::{Arc, PoisonError};

use jiff::Timestamp;
use sqlx::SqliteConnection;

use super::{Database, StorageError, Transaction};
use crate::domain::{
    Catalog, Grouping, RefIdentifier, RefNode, RefNumber, RefType, RefTypeNames, SortOrder,
    name_key,
};

/// What is stored of a ref besides its place in the tree.
#[derive(Debug, Clone)]
pub struct StoredRef {
    pub description: String,
    pub cover: Option<String>,
    pub revision: i64,
    /// Without a value, the one of the type applies.
    pub sort_order: Option<SortOrder>,
    pub grouping: Option<Grouping>,
}

#[derive(Debug, Clone)]
pub struct NewRefTypeRecord<'a> {
    pub key: &'a str,
    pub names: &'a RefTypeNames,
    pub icon: &'a str,
    pub color: &'a str,
    pub sort_order: SortOrder,
    pub grouping: Grouping,
}

/// Where a text that mentions refs is stored.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum TextOwner {
    Caption(String),
    Description(RefNumber),
    /// A caption kept by an operation: the previous one, or the one it applied.
    Operation {
        caption: i64,
        applied: bool,
    },
}

/// A stored text and the refs it mentions.
#[derive(Debug, Clone)]
pub struct Mention {
    pub owner: TextOwner,
    pub text: String,
    pub refs: Vec<RefNumber>,
}

/// The number of items that carry a ref, and when it was last used.
pub type RefUse = (u64, Option<i64>);

fn numbers_json(numbers: &[RefNumber]) -> String {
    let list: Vec<String> = numbers.iter().map(|number| number.0.to_string()).collect();
    format!("[{}]", list.join(","))
}

fn sort_order(name: &str) -> Result<SortOrder, StorageError> {
    SortOrder::from_name(name).ok_or(StorageError::Corrupted("sort order"))
}

fn grouping(name: &str) -> Result<Grouping, StorageError> {
    Grouping::from_name(name).ok_or(StorageError::Corrupted("grouping"))
}

async fn load_catalog(connection: &mut SqliteConnection) -> Result<Catalog, StorageError> {
    let types = sqlx::query!(
        r#"SELECT key AS "key!", name_en, name_fr, icon, color,
                  visible_to_guests AS "visible_to_guests!: bool",
                  built_in AS "built_in!: bool", sort_order, grouping
           FROM ref_types ORDER BY position, key"#
    )
    .fetch_all(&mut *connection)
    .await?
    .into_iter()
    .map(|row| {
        Ok(RefType {
            key: row.key,
            built_in: row.built_in,
            names: RefTypeNames {
                en: row.name_en,
                fr: row.name_fr,
            },
            icon: row.icon,
            color: row.color,
            visible_to_guests: row.visible_to_guests,
            sort_order: sort_order(&row.sort_order)?,
            grouping: grouping(&row.grouping)?,
        })
    })
    .collect::<Result<_, StorageError>>()?;
    let mut aliases: HashMap<i64, Vec<String>> = HashMap::new();
    for row in sqlx::query!("SELECT ref_node, alias FROM ref_aliases ORDER BY ref_node, rowid")
        .fetch_all(&mut *connection)
        .await?
    {
        aliases.entry(row.ref_node).or_default().push(row.alias);
    }
    let nodes = sqlx::query!(
        r#"SELECT number AS "number!", identifier, ref_type, name, parent FROM ref_nodes
           ORDER BY number"#
    )
    .fetch_all(&mut *connection)
    .await?
    .into_iter()
    .map(|row| {
        Ok(RefNode {
            number: RefNumber(row.number),
            identifier: RefIdentifier::parse(&row.identifier)
                .ok_or(StorageError::Corrupted("ref identifier"))?,
            ref_type: row.ref_type,
            name: row.name,
            parent: row.parent.map(RefNumber),
            aliases: aliases.remove(&row.number).unwrap_or_default(),
        })
    })
    .collect::<Result<_, StorageError>>()?;
    Ok(Catalog::new(types, nodes))
}

impl Database {
    /// Every type and ref, as the connection sees them. What is read here is not kept: the
    /// transaction may have changed something that will never be committed.
    pub(crate) async fn catalog(
        &self,
        connection: &mut SqliteConnection,
    ) -> Result<Arc<Catalog>, StorageError> {
        Ok(self.catalog_at_generation(connection).await?.1)
    }

    /// A transaction that only reads, and the catalog it sees, kept for the next ones.
    ///
    /// Nothing here may ask the pool for a second connection: readers that each hold one
    /// would wait for each other.
    pub(crate) async fn read_with_catalog(
        &self,
    ) -> Result<(Transaction, Arc<Catalog>), StorageError> {
        let mut transaction = self.read().await?;
        let (generation, catalog) = self.catalog_at_generation(&mut transaction).await?;
        let mut kept = self.catalog.lock().unwrap_or_else(PoisonError::into_inner);
        // An older snapshot must not replace a newer catalog.
        if kept.as_ref().is_none_or(|(known, _)| *known < generation) {
            *kept = Some((generation, Arc::clone(&catalog)));
        }
        drop(kept);
        Ok((transaction, catalog))
    }

    async fn catalog_at_generation(
        &self,
        connection: &mut SqliteConnection,
    ) -> Result<(i64, Arc<Catalog>), StorageError> {
        let generation =
            sqlx::query_scalar!(r#"SELECT generation AS "generation!" FROM catalog_state"#)
                .fetch_one(&mut *connection)
                .await?;
        let kept = self
            .catalog
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        if let Some((known, catalog)) = kept
            && known == generation
        {
            return Ok((generation, catalog));
        }
        Ok((generation, Arc::new(load_catalog(connection).await?)))
    }
}

/// Adds a ref under its parent, which must exist.
pub(crate) async fn insert_ref(
    connection: &mut SqliteConnection,
    ref_type: &str,
    name: &str,
    parent: Option<RefNumber>,
    now: Timestamp,
) -> Result<RefNode, StorageError> {
    let identifier = RefIdentifier::random();
    let text = identifier.to_string();
    let key = name_key(name);
    let parent_number = parent.map(|parent| parent.0);
    let created_at = now.as_second();
    let number = sqlx::query_scalar!(
        r#"INSERT INTO ref_nodes (identifier, ref_type, name, name_key, parent, created_at)
           VALUES (?, ?, ?, ?, ?, ?) RETURNING number AS "number!""#,
        text,
        ref_type,
        name,
        key,
        parent_number,
        created_at,
    )
    .fetch_one(&mut *connection)
    .await?;
    sqlx::query!(
        "INSERT INTO ref_closure (ancestor, descendant, depth)
         SELECT ancestor, ?1, depth + 1 FROM ref_closure WHERE descendant = ?2
         UNION ALL SELECT ?1, ?1, 0",
        number,
        parent_number,
    )
    .execute(&mut *connection)
    .await?;
    Ok(RefNode {
        number: RefNumber(number),
        identifier,
        ref_type: ref_type.to_owned(),
        name: name.to_owned(),
        parent,
        aliases: Vec::new(),
    })
}

/// Changes the type, name or parent of a ref. The closure is rebuilt separately.
pub(crate) async fn place_ref(
    connection: &mut SqliteConnection,
    node: &RefNode,
) -> Result<(), StorageError> {
    let key = name_key(&node.name);
    let parent = node.parent.map(|parent| parent.0);
    sqlx::query!(
        "UPDATE ref_nodes SET ref_type = ?, name = ?, name_key = ?, parent = ?,
             revision = revision + 1
         WHERE number = ?",
        node.ref_type,
        node.name,
        key,
        parent,
        node.number.0,
    )
    .execute(&mut *connection)
    .await?;
    Ok(())
}

/// Frees the name of a ref that is about to be removed, for the one that replaces it.
pub(crate) async fn release_name(
    connection: &mut SqliteConnection,
    number: RefNumber,
) -> Result<(), StorageError> {
    sqlx::query!(
        "UPDATE ref_nodes SET name_key = char(1) || number WHERE number = ?",
        number.0
    )
    .execute(&mut *connection)
    .await?;
    Ok(())
}

pub(crate) async fn set_aliases(
    connection: &mut SqliteConnection,
    number: RefNumber,
    aliases: &[String],
) -> Result<(), StorageError> {
    sqlx::query!("DELETE FROM ref_aliases WHERE ref_node = ?", number.0)
        .execute(&mut *connection)
        .await?;
    for alias in aliases {
        sqlx::query!(
            "INSERT OR IGNORE INTO ref_aliases (ref_node, alias) VALUES (?, ?)",
            number.0,
            alias
        )
        .execute(&mut *connection)
        .await?;
    }
    Ok(())
}

/// Removes a ref that no other is under, with what was attached to it.
pub(crate) async fn remove_ref(
    connection: &mut SqliteConnection,
    number: RefNumber,
) -> Result<(), StorageError> {
    sqlx::query!("DELETE FROM media_refs WHERE ref_node = ?", number.0)
        .execute(&mut *connection)
        .await?;
    sqlx::query!("DELETE FROM ref_nodes WHERE number = ?", number.0)
        .execute(&mut *connection)
        .await?;
    Ok(())
}

/// Writes again where these refs are, from the catalog.
pub(crate) async fn rebuild_closure(
    connection: &mut SqliteConnection,
    catalog: &Catalog,
    refs: &[RefNumber],
) -> Result<(), StorageError> {
    let list = numbers_json(refs);
    sqlx::query!(
        "DELETE FROM ref_closure WHERE descendant IN (SELECT value FROM json_each(?))",
        list
    )
    .execute(&mut *connection)
    .await?;
    for &number in refs {
        for (depth, ancestor) in (0_i64..).zip(catalog.chain(number).into_iter().rev()) {
            sqlx::query!(
                "INSERT INTO ref_closure (ancestor, descendant, depth) VALUES (?, ?, ?)",
                ancestor.number.0,
                number.0,
                depth,
            )
            .execute(&mut *connection)
            .await?;
        }
    }
    Ok(())
}

/// Counts again the items of these refs, after the tree changed.
pub(crate) async fn recount(
    connection: &mut SqliteConnection,
    refs: &[RefNumber],
) -> Result<(), StorageError> {
    for number in refs {
        sqlx::query!(
            "UPDATE ref_nodes SET media_count = (
                 SELECT COUNT(DISTINCT carried.media_item) FROM ref_closure AS below
                 CROSS JOIN media_refs AS carried ON carried.ref_node = below.descendant
                 WHERE below.ancestor = ?1)
             WHERE number = ?1",
            number.0
        )
        .execute(&mut *connection)
        .await?;
    }
    Ok(())
}

/// The counts and last uses of these refs.
pub(crate) async fn ref_uses(
    connection: &mut SqliteConnection,
    refs: &[RefNumber],
) -> Result<HashMap<RefNumber, RefUse>, StorageError> {
    let list = numbers_json(refs);
    Ok(sqlx::query!(
        r#"SELECT number AS "number!", media_count AS "media_count!", used_at FROM ref_nodes
           WHERE number IN (SELECT value FROM json_each(?))"#,
        list
    )
    .fetch_all(&mut *connection)
    .await?
    .into_iter()
    .map(|row| {
        (
            RefNumber(row.number),
            (row.media_count.unsigned_abs(), row.used_at),
        )
    })
    .collect())
}

pub(crate) async fn mark_used(
    connection: &mut SqliteConnection,
    refs: &[RefNumber],
    now: Timestamp,
) -> Result<(), StorageError> {
    let list = numbers_json(refs);
    let now = now.as_second();
    sqlx::query!(
        "UPDATE ref_nodes SET used_at = ? WHERE number IN (SELECT value FROM json_each(?))",
        now,
        list
    )
    .execute(&mut *connection)
    .await?;
    Ok(())
}

pub(crate) async fn stored_ref(
    connection: &mut SqliteConnection,
    number: RefNumber,
) -> Result<Option<StoredRef>, StorageError> {
    sqlx::query!(
        "SELECT description, cover, revision, sort_order, grouping FROM ref_nodes
         WHERE number = ?",
        number.0
    )
    .fetch_optional(&mut *connection)
    .await?
    .map(|row| {
        Ok(StoredRef {
            description: row.description,
            cover: row.cover,
            revision: row.revision,
            sort_order: row.sort_order.as_deref().map(sort_order).transpose()?,
            grouping: row.grouping.as_deref().map(grouping).transpose()?,
        })
    })
    .transpose()
}

/// Sets how the photos of a ref are shown. The revision stays: no edit is overtaken.
pub(crate) async fn set_display(
    connection: &mut SqliteConnection,
    number: RefNumber,
    sort_order: Option<SortOrder>,
    grouping: Option<Grouping>,
) -> Result<(), StorageError> {
    let sort_order = sort_order.map(SortOrder::name);
    let grouping = grouping.map(Grouping::name);
    sqlx::query!(
        "UPDATE ref_nodes SET sort_order = ?, grouping = ? WHERE number = ?",
        sort_order,
        grouping,
        number.0
    )
    .execute(&mut *connection)
    .await?;
    Ok(())
}

pub(crate) async fn set_cover(
    connection: &mut SqliteConnection,
    number: RefNumber,
    cover: Option<&str>,
) -> Result<(), StorageError> {
    sqlx::query!(
        "UPDATE ref_nodes SET cover = ? WHERE number = ?",
        cover,
        number.0
    )
    .execute(&mut *connection)
    .await?;
    Ok(())
}

pub(crate) async fn bump_revision(
    connection: &mut SqliteConnection,
    number: RefNumber,
) -> Result<(), StorageError> {
    sqlx::query!(
        "UPDATE ref_nodes SET revision = revision + 1 WHERE number = ?",
        number.0
    )
    .execute(&mut *connection)
    .await?;
    Ok(())
}

pub(crate) async fn insert_ref_type(
    connection: &mut SqliteConnection,
    ref_type: &NewRefTypeRecord<'_>,
) -> Result<(), StorageError> {
    let sort_order = ref_type.sort_order.name();
    let grouping = ref_type.grouping.name();
    sqlx::query!(
        "INSERT INTO ref_types
             (key, name_en, name_fr, icon, color, visible_to_guests, built_in, position,
              sort_order, grouping)
         VALUES (?, ?, ?, ?, ?, 1, 0, 1000, ?, ?)",
        ref_type.key,
        ref_type.names.en,
        ref_type.names.fr,
        ref_type.icon,
        ref_type.color,
        sort_order,
        grouping,
    )
    .execute(&mut *connection)
    .await?;
    Ok(())
}

pub(crate) async fn update_ref_type(
    connection: &mut SqliteConnection,
    ref_type: &RefType,
) -> Result<(), StorageError> {
    let sort_order = ref_type.sort_order.name();
    let grouping = ref_type.grouping.name();
    sqlx::query!(
        "UPDATE ref_types SET name_en = ?, name_fr = ?, icon = ?, color = ?,
             visible_to_guests = ?, sort_order = ?, grouping = ?
         WHERE key = ?",
        ref_type.names.en,
        ref_type.names.fr,
        ref_type.icon,
        ref_type.color,
        ref_type.visible_to_guests,
        sort_order,
        grouping,
        ref_type.key,
    )
    .execute(&mut *connection)
    .await?;
    Ok(())
}

pub(crate) async fn delete_ref_type(
    connection: &mut SqliteConnection,
    key: &str,
) -> Result<(), StorageError> {
    sqlx::query!("DELETE FROM ref_types WHERE key = ?", key)
        .execute(&mut *connection)
        .await?;
    Ok(())
}

/// The refs that the text of a ref mentions.
pub(crate) async fn description_refs(
    connection: &mut SqliteConnection,
    source: RefNumber,
) -> Result<Vec<RefNumber>, StorageError> {
    Ok(sqlx::query_scalar!(
        "SELECT target FROM description_mentions WHERE source = ?",
        source.0
    )
    .fetch_all(&mut *connection)
    .await?
    .into_iter()
    .map(RefNumber)
    .collect())
}

/// The refs whose text mentions this one.
pub(crate) async fn backlinks(
    connection: &mut SqliteConnection,
    target: RefNumber,
) -> Result<Vec<RefNumber>, StorageError> {
    Ok(sqlx::query_scalar!(
        r#"SELECT source AS "source!" FROM description_mentions
         WHERE target = ?1 AND source <> ?1"#,
        target.0
    )
    .fetch_all(&mut *connection)
    .await?
    .into_iter()
    .map(RefNumber)
    .collect())
}

/// Every stored text that mentions one of these refs, and the texts of `described`, each
/// with all that it mentions.
pub(crate) async fn mentions_of(
    connection: &mut SqliteConnection,
    refs: &[RefNumber],
    described: &[RefNumber],
) -> Result<Vec<Mention>, StorageError> {
    let list = numbers_json(refs);
    let mut found: HashMap<TextOwner, Mention> = HashMap::new();
    let mut add = |owner: TextOwner, text: String, mentioned: Option<i64>| {
        let mention = found.entry(owner.clone()).or_insert_with(|| Mention {
            owner,
            text,
            refs: Vec::new(),
        });
        mention.refs.extend(mentioned.map(RefNumber));
    };
    for row in sqlx::query!(
        r#"SELECT media_items.identifier AS "item!", media_items.caption AS "text!",
                  media_refs.ref_node AS "ref_node!"
           FROM media_items
           JOIN media_refs ON media_refs.media_item = media_items.identifier
                          AND media_refs.origin = 'caption'
           WHERE media_items.identifier IN (
               SELECT media_item FROM media_refs
               WHERE origin = 'caption' AND ref_node IN (SELECT value FROM json_each(?)))"#,
        list
    )
    .fetch_all(&mut *connection)
    .await?
    {
        add(TextOwner::Caption(row.item), row.text, Some(row.ref_node));
    }
    let described = numbers_json(described);
    for row in sqlx::query!(
        r#"SELECT ref_nodes.number AS "number!", ref_nodes.description AS "text!",
                  description_mentions.target AS "target?"
           FROM ref_nodes
           LEFT JOIN description_mentions ON description_mentions.source = ref_nodes.number
           WHERE ref_nodes.number IN (SELECT value FROM json_each(?1))
              OR ref_nodes.number IN (
                  SELECT source FROM description_mentions
                  WHERE target IN (SELECT value FROM json_each(?2)))"#,
        described,
        list
    )
    .fetch_all(&mut *connection)
    .await?
    {
        add(
            TextOwner::Description(RefNumber(row.number)),
            row.text,
            row.target,
        );
    }
    for row in sqlx::query!(
        r#"SELECT operation_captions.number AS "number!",
                  operation_caption_refs.applied AS "applied!: bool",
                  CASE WHEN operation_caption_refs.applied THEN operation_captions.applied
                       ELSE operation_captions.previous END AS "text!: String",
                  operation_caption_refs.ref_node AS "ref_node!"
           FROM operation_captions
           JOIN operation_caption_refs
             ON operation_caption_refs.caption = operation_captions.number
           WHERE operation_captions.number IN (
               SELECT caption FROM operation_caption_refs
               WHERE ref_node IN (SELECT value FROM json_each(?)))"#,
        list
    )
    .fetch_all(&mut *connection)
    .await?
    {
        add(
            TextOwner::Operation {
                caption: row.number,
                applied: row.applied,
            },
            row.text,
            Some(row.ref_node),
        );
    }
    Ok(found.into_values().collect())
}

/// Stores a text that was rewritten and what it now mentions. A caption or description
/// whose words changed gets a new revision.
pub(crate) async fn save_mention(
    connection: &mut SqliteConnection,
    mention: &Mention,
    changed: bool,
    now: Timestamp,
) -> Result<(), StorageError> {
    let refs = numbers_json(&mention.refs);
    match &mention.owner {
        TextOwner::Caption(item) => {
            if changed {
                sqlx::query!(
                    "UPDATE media_items SET caption = ?, caption_revision = caption_revision + 1
                     WHERE identifier = ?",
                    mention.text,
                    item
                )
                .execute(&mut *connection)
                .await?;
            }
            super::annotations::set_caption_refs(connection, item, &mention.refs, now).await?;
        }
        TextOwner::Description(source) => {
            if changed {
                sqlx::query!(
                    "UPDATE ref_nodes SET description = ?, revision = revision + 1
                     WHERE number = ?",
                    mention.text,
                    source.0
                )
                .execute(&mut *connection)
                .await?;
            }
            sqlx::query!(
                "DELETE FROM description_mentions WHERE source = ?",
                source.0
            )
            .execute(&mut *connection)
            .await?;
            sqlx::query!(
                "INSERT OR IGNORE INTO description_mentions (source, target)
                 SELECT ?, value FROM json_each(?)",
                source.0,
                refs
            )
            .execute(&mut *connection)
            .await?;
        }
        TextOwner::Operation { caption, applied } => {
            sqlx::query!(
                "UPDATE operation_captions SET
                     applied = CASE WHEN ?1 THEN ?2 ELSE applied END,
                     previous = CASE WHEN ?1 THEN previous ELSE ?2 END
                 WHERE number = ?3",
                applied,
                mention.text,
                caption
            )
            .execute(&mut *connection)
            .await?;
            sqlx::query!(
                "DELETE FROM operation_caption_refs WHERE caption = ? AND applied = ?",
                caption,
                applied
            )
            .execute(&mut *connection)
            .await?;
            sqlx::query!(
                "INSERT OR IGNORE INTO operation_caption_refs (caption, applied, ref_node)
                 SELECT ?, ?, value FROM json_each(?)",
                caption,
                applied,
                refs
            )
            .execute(&mut *connection)
            .await?;
        }
    }
    Ok(())
}

/// Moves what was attached to a ref, what is kept of it and what maps to it onto another.
/// Origins stay as they are.
pub(crate) async fn move_attachments(
    connection: &mut SqliteConnection,
    source: RefNumber,
    target: RefNumber,
) -> Result<(), StorageError> {
    // An addition that the target already had cannot be taken back without losing it.
    sqlx::query!(
        "UPDATE operation_attachments AS kept SET obsolete = 1
         WHERE kept.ref_node = ?1 AND kept.added = 1
           AND EXISTS (SELECT 1 FROM media_refs AS carried
                       WHERE carried.media_item = kept.media_item AND carried.ref_node = ?2
                         AND carried.origin = kept.origin)
           AND NOT EXISTS (SELECT 1 FROM operation_attachments AS same
                           WHERE same.operation = kept.operation AND same.added = 1
                             AND same.media_item = kept.media_item AND same.ref_node = ?2
                             AND same.origin = kept.origin)",
        source.0,
        target.0
    )
    .execute(&mut *connection)
    .await?;
    sqlx::query!(
        "UPDATE operation_attachments SET ref_node = ?2 WHERE ref_node = ?1",
        source.0,
        target.0
    )
    .execute(&mut *connection)
    .await?;
    sqlx::query!(
        "INSERT OR IGNORE INTO media_refs (media_item, ref_node, origin, author, created_at)
         SELECT media_item, ?2, origin, author, created_at FROM media_refs WHERE ref_node = ?1",
        source.0,
        target.0
    )
    .execute(&mut *connection)
    .await?;
    sqlx::query!("DELETE FROM media_refs WHERE ref_node = ?", source.0)
        .execute(&mut *connection)
        .await?;
    sqlx::query!(
        "UPDATE metadata_refs SET ref_node = ?2 WHERE ref_node = ?1",
        source.0,
        target.0
    )
    .execute(&mut *connection)
    .await?;
    Ok(())
}

/// Gives the cover of a ref to another that has none.
pub(crate) async fn pass_on_cover(
    connection: &mut SqliteConnection,
    source: RefNumber,
    target: RefNumber,
) -> Result<(), StorageError> {
    sqlx::query!(
        "UPDATE ref_nodes SET cover = COALESCE(cover,
             (SELECT cover FROM ref_nodes WHERE number = ?1))
         WHERE number = ?2",
        source.0,
        target.0
    )
    .execute(&mut *connection)
    .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::time::Duration;

    use jiff::Timestamp;
    use tokio::sync::Barrier;

    use super::insert_ref;
    use crate::storage::Database;

    /// As many readers as the pool has connections, all finding the kept catalog out of date.
    #[tokio::test(flavor = "multi_thread")]
    async fn readers_of_a_stale_catalog_do_not_wait_for_each_other() {
        let directory = tempfile::tempdir().unwrap();
        let database = Database::open(directory.path()).await.unwrap();
        let count = database.pool.options().get_max_connections() as usize;
        let barrier = Arc::new(Barrier::new(count));
        let readers: Vec<_> = (0..count)
            .map(|_| {
                let (database, barrier) = (database.clone(), Arc::clone(&barrier));
                tokio::spawn(async move {
                    let held = database.read_with_catalog().await;
                    // Every connection is held at once.
                    barrier.wait().await;
                    held.map(|_| ())
                })
            })
            .collect();
        let finished = async {
            for reader in readers {
                reader.await.unwrap().unwrap();
            }
        };
        tokio::time::timeout(Duration::from_secs(10), finished)
            .await
            .expect("the readers wait for each other");
    }

    #[tokio::test]
    async fn a_catalog_that_is_not_committed_is_not_kept() {
        let directory = tempfile::tempdir().unwrap();
        let database = Database::open(directory.path()).await.unwrap();
        let mut transaction = database.write().await.unwrap();
        insert_ref(
            &mut transaction,
            "Person",
            "Alice",
            None,
            Timestamp::UNIX_EPOCH,
        )
        .await
        .unwrap();
        let changed = database.catalog(&mut transaction).await.unwrap();
        assert_eq!(changed.nodes().count(), 1);
        transaction.rollback().await.unwrap();
        let (_transaction, catalog) = database.read_with_catalog().await.unwrap();
        assert_eq!(catalog.nodes().count(), 0);
    }
}
