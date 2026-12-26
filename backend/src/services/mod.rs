//! Operations shared by the command line, HTTP and, later, other entry points.

mod accounts;
mod annotations;
mod folders;
mod library;
mod refs;
mod restructure;
mod sharing;
mod texts;

pub use accounts::{AccountError, Accounts};
pub use annotations::{
    Action, AnnotationError, Annotations, CaptionMode, Filter, ItemRef, ItemSelection,
    MAXIMUM_FILTER_REFS, MAXIMUM_SELECTION, MediaAnnotations, OperationResult, RefCounts,
    SelectionSummary, SummaryRef, UndoResult,
};
pub use folders::{FolderNode, SourceFolder};
pub use library::{
    DateTree, DirectoryEntry, DirectoryListing, Failure, ImageFile, IndexingState, IndexingStatus,
    Library, LibraryError, MediaPlace, MonthCount, OriginalFile, SourceDirectory, Timeline,
};
pub use refs::{
    PendingRef, RefChange, RefDetail, RefEntry, RefTypeEntry, RefTypeStyle, Suggestion,
};
pub use sharing::{ShareLinkEntry, ShareLinkSettings, SharePreview, Sharing, SharingError};
pub(crate) use texts::stored_meanings;
pub use texts::{Ancestor, Annotated, Issue, IssueCode, Label};
