//! The refs that the metadata of files give to items.

use jiff::Timestamp;
use sqlx::SqliteConnection;

use super::refs::insert_ref;
use super::{Database, StorageError};
use crate::domain::{RefNumber, cleaned_ref_name, name_key};

/// What the files of an item say that refs are made from.
#[derive(Debug, Clone, Default)]
pub struct MetadataValues {
    pub camera: Option<String>,
    pub lens: Option<String>,
    pub keywords: Vec<String>,
}

/// An item indexed before refs existed.
#[derive(Debug, Clone)]
pub struct PendingMetadata {
    pub item: String,
    pub camera: Option<String>,
    pub lens: Option<String>,
    /// What `ExifTool` said, as JSON.
    pub exiftool: String,
}

/// The ref a value means: the one it was mapped to, which may be none since it was
/// deleted, or the root ref of that name, created the first time.
async fn mapped_ref(
    connection: &mut SqliteConnection,
    kind: &str,
    ref_type: &str,
    value: &str,
    now: Timestamp,
) -> Result<Option<RefNumber>, StorageError> {
    let known = sqlx::query!(
        "SELECT ref_node FROM metadata_refs WHERE kind = ? AND value = ?",
        kind,
        value
    )
    .fetch_optional(&mut *connection)
    .await?;
    if let Some(known) = known {
        return Ok(known.ref_node.map(RefNumber));
    }
    let Some(name) = cleaned_ref_name(value) else {
        return Ok(None);
    };
    let key = name_key(&name);
    let mut found = sqlx::query_scalar!(
        r#"SELECT number AS "number!" FROM ref_nodes
           WHERE ref_type = ? AND name_key = ? AND parent IS NULL"#,
        ref_type,
        key
    )
    .fetch_optional(&mut *connection)
    .await?;
    if found.is_none() {
        found = sqlx::query!(
            r#"SELECT ref_nodes.number AS "number!", ref_aliases.alias AS "alias!"
               FROM ref_aliases
               JOIN ref_nodes ON ref_nodes.number = ref_aliases.ref_node
               WHERE ref_nodes.ref_type = ? AND ref_nodes.parent IS NULL"#,
            ref_type
        )
        .fetch_all(&mut *connection)
        .await?
        .into_iter()
        .find(|row| name_key(&row.alias) == key)
        .map(|row| row.number);
    }
    let number = match found {
        Some(number) => RefNumber(number),
        None => {
            insert_ref(connection, ref_type, &name, None, now)
                .await?
                .number
        }
    };
    sqlx::query!(
        "INSERT INTO metadata_refs (kind, value, ref_node) VALUES (?, ?, ?)",
        kind,
        value,
        number.0
    )
    .execute(&mut *connection)
    .await?;
    Ok(Some(number))
}

/// Replaces the attachments of an item that come from its metadata.
pub(super) async fn apply_metadata(
    connection: &mut SqliteConnection,
    item: &str,
    values: &MetadataValues,
    now: Timestamp,
) -> Result<(), StorageError> {
    let wanted = values
        .camera
        .iter()
        .map(|value| ("camera", "Camera", value))
        .chain(values.lens.iter().map(|value| ("lens", "Lens", value)))
        .chain(
            values
                .keywords
                .iter()
                .map(|value| ("keyword", "Keyword", value)),
        );
    let mut refs = Vec::new();
    for (kind, ref_type, value) in wanted {
        if let Some(number) = mapped_ref(connection, kind, ref_type, value, now).await? {
            refs.push(number.0.to_string());
        }
    }
    let list = format!("[{}]", refs.join(","));
    let now = now.as_second();
    sqlx::query!(
        "DELETE FROM media_refs WHERE media_item = ? AND origin = 'metadata'
           AND ref_node NOT IN (SELECT value FROM json_each(?))",
        item,
        list
    )
    .execute(&mut *connection)
    .await?;
    sqlx::query!(
        "INSERT OR IGNORE INTO media_refs (media_item, ref_node, origin, created_at)
         SELECT ?, value, 'metadata', ? FROM json_each(?)",
        item,
        now,
        list
    )
    .execute(&mut *connection)
    .await?;
    sqlx::query!(
        "UPDATE media_items SET metadata_refs_pending = 0 WHERE identifier = ?",
        item
    )
    .execute(&mut *connection)
    .await?;
    Ok(())
}

impl Database {
    /// Some items whose metadata has not given refs yet.
    pub async fn pending_metadata(&self, limit: u32) -> Result<Vec<PendingMetadata>, StorageError> {
        let rows = sqlx::query!(
            r#"SELECT media_items.identifier AS "item!", camera, lens,
                      COALESCE(media_metadata.exiftool, '{}') AS "exiftool!: String"
               FROM media_items
               LEFT JOIN media_metadata ON media_metadata.media_item = media_items.identifier
               WHERE metadata_refs_pending = 1
               LIMIT ?"#,
            limit
        )
        .fetch_all(&self.pool)
        .await?;
        Ok(rows
            .into_iter()
            .map(|row| PendingMetadata {
                item: row.item,
                camera: row.camera,
                lens: row.lens,
                exiftool: row.exiftool,
            })
            .collect())
    }

    /// Makes the refs of a batch of items. Those indexed again meanwhile are left alone.
    pub async fn record_pending_metadata(
        &self,
        batch: &[(String, MetadataValues)],
        now: Timestamp,
    ) -> Result<(), StorageError> {
        let mut transaction = self.write().await?;
        for (item, values) in batch {
            let pending = sqlx::query_scalar!(
                r#"SELECT EXISTS (SELECT 1 FROM media_items
                   WHERE identifier = ? AND metadata_refs_pending = 1) AS "pending!: bool""#,
                item
            )
            .fetch_one(&mut *transaction)
            .await?;
            if pending {
                apply_metadata(&mut transaction, item, values, now).await?;
            }
        }
        transaction.commit().await?;
        Ok(())
    }
}
