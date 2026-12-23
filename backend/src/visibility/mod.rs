//! What guests see: the scope of a guest, and the projection of the library onto it.
//!
//! Everything a guest is sent is computed here, from a [`GuestScope`].

mod library;
mod projection;

pub use library::{
    GuestDetail, GuestError, GuestLibrary, GuestPreview, GuestPreviewRef, GuestRefDetail,
    GuestRefEntry, GuestRefType, GuestShare, GuestText, SharedRef,
};

use crate::authentication::share::AuthenticatedLink;
use crate::domain::{RefNumber, ShareOptions};

/// What one guest may see: a shared ref and the options of its link.
///
/// It can only be built from an authenticated link, or, to tell an admin what a link would
/// show, by [`GuestScope::hypothetical_for_preview`].
#[derive(Debug, Clone, Copy)]
pub struct GuestScope {
    ref_node: RefNumber,
    options: ShareOptions,
}

impl GuestScope {
    pub(crate) fn of_link(link: &AuthenticatedLink) -> Self {
        Self {
            ref_node: link.ref_node(),
            options: link.options(),
        }
    }

    /// The scope a link would have, for an admin deciding whether to create it. Never to
    /// answer a guest.
    pub(crate) fn hypothetical_for_preview(ref_node: RefNumber, options: ShareOptions) -> Self {
        Self { ref_node, options }
    }

    pub(crate) fn ref_node(&self) -> RefNumber {
        self.ref_node
    }

    pub(crate) fn options(&self) -> ShareOptions {
        self.options
    }
}
