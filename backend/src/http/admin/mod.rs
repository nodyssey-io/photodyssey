//! Admin routes, under `/api/admin`.

mod account;
mod annotations;
mod cookie;
mod identity_providers;
mod media;
mod refs;
mod session;
mod shapes;
mod sharing;
mod sources;

use axum::extract::DefaultBodyLimit;
use axum::middleware;
use utoipa_axum::router::{OpenApiRouter, UtoipaMethodRouterExt as _};
use utoipa_axum::routes;

use super::ApplicationState;
pub(super) use media::{
    CapturePrecision, DateQuery, DaysQuery, ImageSizeName, LASTING, MediaKindName, OrderQuery,
    PASSING, VideoStatus, accepted, attachment, filter, undated_file, video_response,
};
pub(super) use refs::{RefColor, RefIcon, named};
pub(super) use shapes::{Grouping, SortOrder};

/// A text of 20,000 characters, however its JSON escapes them.
const MAXIMUM_TEXT_BODY_BYTES: usize = 256 * 1024;
/// A list of 100,000 identifiers, with a text.
const MAXIMUM_SELECTION_BODY_BYTES: usize = 5 * 1024 * 1024;

/// Routes that need a signed-in admin.
fn signed_in_routes() -> OpenApiRouter<ApplicationState> {
    OpenApiRouter::new()
        .routes(routes!(session::get_admin_session))
        .routes(routes!(account::update_account_preferences))
        .routes(routes!(account::change_password))
        .routes(routes!(sources::list_directory_entries))
        .routes(routes!(
            sources::list_source_directories,
            sources::add_source_directory
        ))
        .routes(routes!(sources::remove_source_directory))
        .routes(routes!(sources::scan_source_directory))
        .routes(routes!(
            sources::get_indexing_status,
            sources::update_indexing_status
        ))
        .routes(routes!(sources::list_indexing_failures))
        .routes(routes!(media::get_date_tree))
        .routes(routes!(media::get_folder_tree))
        .routes(routes!(media::get_timeline))
        .routes(routes!(media::get_timeline_month))
        .routes(routes!(media::get_media_item))
        .routes(routes!(media::get_media_image))
        .routes(routes!(media::get_media_original))
        .routes(routes!(media::get_media_video_status))
        .routes(routes!(media::get_media_video))
        .routes(routes!(refs::list_ref_types, refs::create_ref_type))
        .routes(routes!(refs::update_ref_type, refs::delete_ref_type))
        .routes(routes!(refs::list_refs, refs::create_ref))
        .routes(
            routes!(refs::get_ref, refs::update_ref, refs::delete_ref)
                .layer(DefaultBodyLimit::max(MAXIMUM_TEXT_BODY_BYTES)),
        )
        .routes(routes!(refs::set_ref_display))
        .routes(routes!(refs::list_ref_children))
        .routes(routes!(refs::merge_ref))
        .routes(routes!(refs::list_ref_backlinks))
        .routes(routes!(refs::get_ref_counts))
        .routes(routes!(refs::suggest_refs))
        .routes(routes!(refs::preview_text).layer(DefaultBodyLimit::max(MAXIMUM_TEXT_BODY_BYTES)))
        .routes(
            routes!(annotations::update_caption)
                .layer(DefaultBodyLimit::max(MAXIMUM_TEXT_BODY_BYTES)),
        )
        .routes(
            routes!(annotations::summarize_selection)
                .layer(DefaultBodyLimit::max(MAXIMUM_SELECTION_BODY_BYTES)),
        )
        .routes(
            routes!(annotations::apply_media_operation)
                .layer(DefaultBodyLimit::max(MAXIMUM_SELECTION_BODY_BYTES)),
        )
        .routes(routes!(annotations::undo_media_operation))
        .routes(routes!(
            sharing::list_share_links,
            sharing::create_share_link
        ))
        .routes(routes!(
            sharing::update_share_link,
            sharing::revoke_share_link
        ))
        .routes(routes!(sharing::replace_share_address))
        .routes(routes!(sharing::open_share_preview))
        .routes(routes!(sharing::preview_share))
        .routes(
            routes!(sharing::set_media_sharing)
                .layer(DefaultBodyLimit::max(MAXIMUM_SELECTION_BODY_BYTES)),
        )
}

fn public_routes() -> OpenApiRouter<ApplicationState> {
    OpenApiRouter::new()
        .routes(routes!(identity_providers::list_identity_providers))
        .routes(routes!(session::sign_in_with_password))
        .routes(routes!(session::sign_out))
}

pub(super) fn routes(state: &ApplicationState) -> OpenApiRouter<ApplicationState> {
    // `route_layer` covers every method of a path, so `DELETE /api/admin/session`, which shares
    // its path with a protected `GET`, is merged after the layer.
    signed_in_routes()
        .route_layer(middleware::from_fn_with_state(
            state.clone(),
            session::require_session,
        ))
        .merge(public_routes())
}

pub(super) fn described_routes() -> OpenApiRouter<ApplicationState> {
    signed_in_routes().merge(public_routes())
}
