//! What a share link lets its guests see.

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[allow(clippy::struct_excessive_bools)] // Independent choices, each on or off.
pub struct ShareOptions {
    pub include_captions: bool,
    /// Text and cover of the visible refs outside the shared one.
    pub include_ref_texts: bool,
    pub include_capture_date: bool,
    pub include_camera_metadata: bool,
    pub include_location: bool,
    pub allow_original_download: bool,
}

/// The types of the refs that come from what the camera recorded.
pub const CAMERA_REF_TYPES: [&str; 2] = ["Camera", "Lens"];
