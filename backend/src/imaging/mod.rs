//! Generated images: external tools, rendering and the files they produce.

mod exiftool;
mod gain_map;
mod profile;
mod render;
mod store;
mod tools;
mod video;

/// The version of the rules that produce generated images. Raise it when a change makes them
/// differ: items rendered with an earlier one are rendered again in the background.
pub const RENDERING_VERSION: u32 = 2;

pub use exiftool::ExifTool;
pub use render::{Picture, Renderer, VideoFacts};
pub use store::{ImageSize, ImageStore, Workspace};
pub use tools::{ToolCheckError, ToolError, ToolSettings, Tools};
