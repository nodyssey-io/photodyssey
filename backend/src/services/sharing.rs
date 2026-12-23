//! Share links, as admins manage them.

use jiff::Timestamp;

use super::annotations::{AnnotationError, Annotations, ItemSelection, selection_of};
use super::refs::number_of;
use super::texts::{Label, label};
use crate::authentication::session::SessionToken;
use crate::domain::{Catalog, Clock, RefIdentifier, RefNumber, ShareLinkIdentifier, ShareOptions};
use crate::storage::selection::select;
use crate::storage::sharing::{
    NewShareLinkRecord, StoredShareLink, delete_share_link, find_share_link, insert_share_link,
    list_share_links, replace_share_secret, set_never_shared, unshared_counts, update_share_link,
};
use crate::storage::{Database, StorageError};
use crate::visibility::{GuestError, GuestLibrary, GuestPreviewRef, GuestScope};

const MAXIMUM_NAME_CHARACTERS: usize = 200;
/// Refs a preview tells about.
const MAXIMUM_PREVIEW_REFS: usize = 200;

#[derive(Debug, thiserror::Error)]
pub enum SharingError {
    #[error("the expiry is not in the future")]
    InvalidExpiry,
    #[error(transparent)]
    Annotation(#[from] AnnotationError),
    #[error("the secret could not be drawn")]
    Random,
}

impl From<StorageError> for SharingError {
    fn from(error: StorageError) -> Self {
        Self::Annotation(error.into())
    }
}

impl From<sqlx::Error> for SharingError {
    fn from(error: sqlx::Error) -> Self {
        Self::Annotation(error.into())
    }
}

impl From<GuestError> for SharingError {
    fn from(error: GuestError) -> Self {
        Self::Annotation(match error {
            GuestError::NotFound => AnnotationError::NotFound,
            GuestError::Malformed => AnnotationError::Malformed,
            GuestError::Storage(error) => AnnotationError::Storage(error),
        })
    }
}

#[derive(Debug, Clone)]
pub struct ShareLinkEntry {
    pub identifier: ShareLinkIdentifier,
    pub ref_node: Label,
    pub name: String,
    pub options: ShareOptions,
    pub created_at: Timestamp,
    pub expires_at: Option<Timestamp>,
    pub expired: bool,
    pub last_opened_at: Option<Timestamp>,
}

/// What the admin chooses about a link.
#[derive(Debug, Clone)]
pub struct ShareLinkSettings {
    pub name: String,
    pub options: ShareOptions,
    pub expires_at: Option<Timestamp>,
}

#[derive(Debug, Clone)]
pub struct SharePreview {
    pub item_count: u64,
    pub video_count: u64,
    pub never_shared_count: u64,
    pub mentioned_only_count: u64,
    pub ref_text_count: u64,
    pub refs: Vec<GuestPreviewRef>,
}

#[derive(Clone)]
pub struct Sharing {
    database: Database,
    clock: Clock,
    guests: GuestLibrary,
}

fn entry(catalog: &Catalog, link: StoredShareLink, now: Timestamp) -> Option<ShareLinkEntry> {
    Some(ShareLinkEntry {
        expired: link.expired(now),
        identifier: link.identifier,
        ref_node: label(catalog, link.ref_node)?,
        name: link.name,
        options: link.options,
        created_at: link.created_at,
        expires_at: link.expires_at,
        last_opened_at: link.last_opened_at,
    })
}

fn link_name(name: &str) -> Result<&str, SharingError> {
    let name = name.trim();
    if name.chars().count() > MAXIMUM_NAME_CHARACTERS || name.chars().any(char::is_control) {
        return Err(AnnotationError::InvalidName.into());
    }
    Ok(name)
}

/// A secret to put in an address, and what to keep of it.
fn secret() -> Result<(SessionToken, [u8; 32]), SharingError> {
    let secret = SessionToken::random().map_err(|_| SharingError::Random)?;
    let hash = secret.hash();
    Ok((secret, hash))
}

/// Instants are kept to the second.
fn whole_seconds(instant: Timestamp) -> Timestamp {
    Timestamp::from_second(instant.as_second()).unwrap_or(instant)
}

impl Sharing {
    #[must_use]
    pub fn new(database: Database, clock: Clock, guests: GuestLibrary) -> Self {
        Self {
            database,
            clock,
            guests,
        }
    }

    fn now(&self) -> Timestamp {
        whole_seconds((self.clock)())
    }

    pub async fn links(
        &self,
        ref_node: Option<RefIdentifier>,
    ) -> Result<Vec<ShareLinkEntry>, SharingError> {
        let mut transaction = self.database.read().await?;
        let catalog = self.database.catalog(&mut transaction).await?;
        let number = ref_node
            .map(|identifier| number_of(&catalog, identifier))
            .transpose()?;
        let now = self.now();
        Ok(list_share_links(&mut transaction)
            .await?
            .into_iter()
            .filter(|link| number.is_none_or(|number| link.ref_node == number))
            .filter_map(|link| entry(&catalog, link, now))
            .collect())
    }

    async fn found(
        &self,
        transaction: &mut crate::storage::Transaction,
        identifier: ShareLinkIdentifier,
    ) -> Result<StoredShareLink, SharingError> {
        Ok(find_share_link(transaction, identifier)
            .await?
            .ok_or(AnnotationError::NotFound)?)
    }

    async fn committed(
        &self,
        mut transaction: crate::storage::Transaction,
        identifier: ShareLinkIdentifier,
    ) -> Result<ShareLinkEntry, SharingError> {
        let catalog = self.database.catalog(&mut transaction).await?;
        let link = self.found(&mut transaction, identifier).await?;
        let entry = entry(&catalog, link, self.now()).ok_or(AnnotationError::NotFound)?;
        transaction.commit().await?;
        Ok(entry)
    }

    /// Creates a link, and returns the secret of its address, which is not kept.
    pub async fn create(
        &self,
        ref_node: RefIdentifier,
        settings: ShareLinkSettings,
    ) -> Result<(ShareLinkEntry, SessionToken), SharingError> {
        let name = link_name(&settings.name)?;
        let now = self.now();
        let expires_at = settings.expires_at.map(whole_seconds);
        let (secret, secret_hash) = secret()?;
        let mut transaction = self.database.write().await?;
        let catalog = self.database.catalog(&mut transaction).await?;
        let number = number_of(&catalog, ref_node)?;
        if expires_at.is_some_and(|expires_at| expires_at <= now) {
            return Err(SharingError::InvalidExpiry);
        }
        let identifier = ShareLinkIdentifier::random();
        insert_share_link(
            &mut transaction,
            &NewShareLinkRecord {
                identifier,
                ref_node: number,
                name,
                secret_hash: &secret_hash,
                options: settings.options,
                created_at: now,
                expires_at,
            },
        )
        .await?;
        Ok((self.committed(transaction, identifier).await?, secret))
    }

    pub async fn update(
        &self,
        identifier: ShareLinkIdentifier,
        settings: ShareLinkSettings,
    ) -> Result<ShareLinkEntry, SharingError> {
        let name = link_name(&settings.name)?;
        let now = self.now();
        let expires_at = settings.expires_at.map(whole_seconds);
        let mut transaction = self.database.write().await?;
        let link = self.found(&mut transaction, identifier).await?;
        // An expired link can still be renamed: only a new expiry must be in the future.
        if expires_at != link.expires_at && expires_at.is_some_and(|expires_at| expires_at <= now) {
            return Err(SharingError::InvalidExpiry);
        }
        update_share_link(
            &mut transaction,
            link.number,
            name,
            settings.options,
            expires_at,
        )
        .await?;
        self.committed(transaction, identifier).await
    }

    pub async fn revoke(&self, identifier: ShareLinkIdentifier) -> Result<(), SharingError> {
        let mut transaction = self.database.write().await?;
        let link = self.found(&mut transaction, identifier).await?;
        delete_share_link(&mut transaction, link.number).await?;
        transaction.commit().await?;
        Ok(())
    }

    /// Gives a link a new address: the previous one and its sessions end.
    pub async fn replace_address(
        &self,
        identifier: ShareLinkIdentifier,
    ) -> Result<(ShareLinkEntry, SessionToken), SharingError> {
        let (secret, secret_hash) = secret()?;
        let mut transaction = self.database.write().await?;
        let link = self.found(&mut transaction, identifier).await?;
        replace_share_secret(&mut transaction, link.number, &secret_hash).await?;
        Ok((self.committed(transaction, identifier).await?, secret))
    }

    /// What a link with these options would show, computed as for its guests.
    pub async fn preview(
        &self,
        ref_node: RefIdentifier,
        options: ShareOptions,
    ) -> Result<SharePreview, SharingError> {
        let (number, never_shared_count, mentioned_only_count) = {
            let mut transaction = self.database.read().await?;
            let catalog = self.database.catalog(&mut transaction).await?;
            let number: RefNumber = number_of(&catalog, ref_node)?;
            let (never_shared, mentioned_only) = unshared_counts(&mut transaction, number).await?;
            (number, never_shared, mentioned_only)
        };
        let scope = GuestScope::hypothetical_for_preview(number, options);
        let preview = self.guests.preview(&scope).await?;
        let mut refs = preview.refs;
        refs.truncate(MAXIMUM_PREVIEW_REFS);
        Ok(SharePreview {
            item_count: preview.item_count,
            video_count: preview.video_count,
            never_shared_count,
            mentioned_only_count,
            ref_text_count: preview.ref_text_count,
            refs,
        })
    }

    /// Marks the selected photos as never to be shared, or removes the mark.
    pub async fn set_never_shared(
        &self,
        selection: &ItemSelection,
        never_shared: bool,
    ) -> Result<u64, SharingError> {
        let mut transaction = self.database.write().await?;
        let catalog = self.database.catalog(&mut transaction).await?;
        let selection = selection_of(&catalog, selection)?;
        select(&mut transaction, &selection).await?;
        let changed = set_never_shared(&mut transaction, never_shared).await?;
        transaction.commit().await?;
        Ok(changed)
    }
}

impl Annotations {
    /// The refs with an unexpired link that hold one of these: the refs themselves or
    /// ancestors.
    pub(super) async fn shares_above(
        &self,
        connection: &mut sqlx::SqliteConnection,
        catalog: &Catalog,
        refs: &[RefNumber],
    ) -> Result<Vec<Label>, AnnotationError> {
        let linked = crate::storage::sharing::linked_refs(connection, (self.clock)()).await?;
        if linked.is_empty() {
            return Ok(Vec::new());
        }
        let numbers = super::texts::distinct(refs.iter().flat_map(|&number| {
            catalog
                .chain(number)
                .into_iter()
                .map(|node| node.number)
                .filter(|number| linked.contains(number))
        }));
        Ok(numbers
            .into_iter()
            .filter_map(|number| label(catalog, number))
            .collect())
    }
}
