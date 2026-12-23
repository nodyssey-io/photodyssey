//! The built frontend, served from the same origin as the API.

use std::path::Path;

use axum::Router;
use tower_http::services::{ServeDir, ServeFile};

pub(super) fn serve<S: Clone + Send + Sync + 'static>(
    router: Router<S>,
    directory: &Path,
) -> Router<S> {
    router
        // Guests get their own, lighter application, whatever the link.
        .route_service(
            "/share/{*path}",
            ServeFile::new(directory.join("share.html")),
        )
        // A missing asset is a 404, not the application page.
        .nest_service("/assets", ServeDir::new(directory.join("assets")))
        .fallback_service(
            ServeDir::new(directory).fallback(ServeFile::new(directory.join("index.html"))),
        )
}
