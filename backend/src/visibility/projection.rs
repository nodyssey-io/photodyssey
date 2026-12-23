//! Which refs a guest sees, how many shared photos each has, and texts without the rest.

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex, PoisonError};

use super::GuestScope;
use super::library::GuestText;
use crate::domain::{CAMERA_REF_TYPES, Catalog, RefIdentifier, RefNode, RefNumber};
use crate::markup::{self, Form, Shown};
use crate::services::{Ancestor, Label, stored_meanings};
use crate::storage::StorageError;
use crate::storage::guest::{SharedCounts, generations, shared_ref_counts};
use sqlx::SqliteConnection;

/// Shares whose visible refs are kept.
const KEPT_SHARES: usize = 64;

/// The refs of a share.
#[derive(Debug, Default)]
struct Visibility {
    item_count: u64,
    video_count: u64,
    /// Every visible ref, with its number of shared photos and its nearest visible ancestor.
    refs: HashMap<RefNumber, (u64, Option<RefNumber>)>,
    /// Visible refs by nearest visible ancestor.
    children: HashMap<RefNumber, Vec<RefNumber>>,
}

/// What a kept value depends on besides the ref: the options that change it, and the state
/// of the attachments and of the tree it was computed from.
type Key = (RefNumber, bool, bool);
type Generations = (i64, i64);
type Kept = HashMap<Key, (Generations, Arc<Visibility>)>;

/// The visible refs of shares, kept while nothing they come from changes.
#[derive(Clone, Default)]
pub(super) struct Cache(Arc<Mutex<Kept>>);

/// The catalog as one guest sees it.
pub(super) struct Projection {
    pub catalog: Arc<Catalog>,
    pub scope: GuestScope,
    visibility: Arc<Visibility>,
}

fn camera_ref(node: &RefNode) -> bool {
    CAMERA_REF_TYPES.contains(&node.ref_type.as_str())
}

/// Refs whose attachments a guest of this scope must not learn anything from.
pub(super) fn unusable_refs(catalog: &Catalog, scope: &GuestScope) -> Vec<RefNumber> {
    if scope.options().include_camera_metadata {
        return Vec::new();
    }
    let mut unusable: Vec<RefNumber> = catalog
        .nodes()
        // The shared ref was named by the admin who shared it.
        .filter(|node| camera_ref(node) && node.number != scope.ref_node())
        .map(|node| node.number)
        .collect();
    unusable.sort_unstable();
    unusable
}

fn compute(catalog: &Catalog, scope: &GuestScope, shared_counts: SharedCounts) -> Visibility {
    let SharedCounts {
        items: item_count,
        videos: video_count,
        refs: counts,
    } = shared_counts;
    let shared = scope.ref_node();
    let hidden_camera = |node: &RefNode| {
        !scope.options().include_camera_metadata && camera_ref(node) && node.number != shared
    };
    let type_visible: HashSet<&str> = catalog
        .types()
        .iter()
        .filter(|ref_type| ref_type.visible_to_guests)
        .map(|ref_type| ref_type.key.as_str())
        .collect();
    let under: HashSet<RefNumber> = catalog.subtree(shared).into_iter().collect();
    let above: HashSet<RefNumber> = catalog
        .chain(shared)
        .iter()
        .map(|node| node.number)
        .filter(|&number| number != shared)
        .collect();

    let mut found: HashMap<RefNumber, u64> = counts
        .into_iter()
        .filter_map(|(number, count)| {
            let node = catalog.node(number)?;
            let shown = !hidden_camera(node)
                && (under.contains(&number) || type_visible.contains(node.ref_type.as_str()));
            shown.then_some((number, count))
        })
        .collect();
    // Every shared photo is under the shared ref, and so under its ancestors.
    for &number in &above {
        found.remove(&number);
        if let Some(node) = catalog.node(number)
            && item_count > 0
            && !hidden_camera(node)
            && type_visible.contains(node.ref_type.as_str())
        {
            found.insert(number, item_count);
        }
    }
    found.insert(shared, item_count);

    let mut refs = HashMap::with_capacity(found.len());
    let mut children: HashMap<RefNumber, Vec<RefNumber>> = HashMap::new();
    for (&number, &count) in &found {
        let chain = catalog.chain(number);
        let parent = chain[..chain.len().saturating_sub(1)]
            .iter()
            .rev()
            .map(|node| node.number)
            .find(|ancestor| found.contains_key(ancestor));
        refs.insert(number, (count, parent));
        if let Some(parent) = parent {
            children.entry(parent).or_default().push(number);
        }
    }
    Visibility {
        item_count,
        video_count,
        refs,
        children,
    }
}

impl Projection {
    /// The projection of what `connection`, inside a read transaction, sees.
    pub(super) async fn load(
        connection: &mut SqliteConnection,
        catalog: Arc<Catalog>,
        cache: &Cache,
        scope: GuestScope,
    ) -> Result<Self, StorageError> {
        let generations = generations(connection).await?;
        let options = scope.options();
        let key = (
            scope.ref_node(),
            options.include_captions,
            options.include_camera_metadata,
        );
        let kept = cache
            .0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(&key)
            .filter(|(at, _)| *at == generations)
            .map(|(_, visibility)| Arc::clone(visibility));
        let visibility = if let Some(visibility) = kept {
            visibility
        } else {
            let unusable = unusable_refs(&catalog, &scope);
            let counts = shared_ref_counts(connection, &scope, &unusable).await?;
            let visibility = Arc::new(compute(&catalog, &scope, counts));
            let mut kept = cache.0.lock().unwrap_or_else(PoisonError::into_inner);
            if kept.len() >= KEPT_SHARES {
                kept.clear();
            }
            kept.insert(key, (generations, Arc::clone(&visibility)));
            visibility
        };
        Ok(Self {
            catalog,
            scope,
            visibility,
        })
    }

    pub(super) fn item_count(&self) -> u64 {
        self.visibility.item_count
    }

    pub(super) fn video_count(&self) -> u64 {
        self.visibility.video_count
    }

    pub(super) fn is_visible(&self, number: RefNumber) -> bool {
        self.visibility.refs.contains_key(&number)
    }

    /// Every visible ref.
    pub(super) fn visible(&self) -> impl Iterator<Item = RefNumber> {
        self.visibility.refs.keys().copied()
    }

    /// The number of a ref, if it is visible: an unknown one and a hidden one are alike.
    pub(super) fn number_of(&self, identifier: RefIdentifier) -> Option<RefNumber> {
        self.catalog
            .number_of(identifier)
            .filter(|&number| self.is_visible(number))
    }

    pub(super) fn count(&self, number: RefNumber) -> u64 {
        self.visibility.refs.get(&number).map_or(0, |found| found.0)
    }

    /// The visible refs whose nearest visible ancestor this one is.
    pub(super) fn children(&self, number: RefNumber) -> &[RefNumber] {
        self.visibility
            .children
            .get(&number)
            .map_or(&[], Vec::as_slice)
    }

    /// The visible ancestors of a ref, from the root.
    pub(super) fn ancestors(&self, number: RefNumber) -> Vec<&RefNode> {
        let mut chain = self.catalog.chain(number);
        chain.pop();
        chain.retain(|node| self.is_visible(node.number));
        chain
    }

    /// Whether the ref is the shared one or inside it.
    pub(super) fn is_within_share(&self, number: RefNumber) -> bool {
        self.catalog
            .chain(number)
            .iter()
            .any(|node| node.number == self.scope.ref_node())
    }

    /// Whether every shared photo carries the ref: it is the shared one or above it.
    pub(super) fn covers_share(&self, number: RefNumber) -> bool {
        self.catalog
            .chain(self.scope.ref_node())
            .iter()
            .any(|node| node.number == number)
    }

    pub(super) fn label(&self, number: RefNumber) -> Option<Label> {
        if !self.is_visible(number) {
            return None;
        }
        let node = self.catalog.node(number)?;
        Some(Label {
            identifier: node.identifier,
            ref_type: node.ref_type.clone(),
            name: node.name.clone(),
            ancestors: self
                .ancestors(number)
                .into_iter()
                .map(|node| Ancestor {
                    identifier: node.identifier,
                    ref_type: node.ref_type.clone(),
                    name: node.name.clone(),
                })
                .collect(),
        })
    }

    /// A stored text for a guest: references to what is not visible are reduced to their
    /// label or bare name, and their tags are left out. `None` when nothing remains.
    pub(super) fn text(&self, raw: &str, mentioned: &[RefNumber]) -> Option<GuestText> {
        let document = markup::parse(raw);
        let meanings = stored_meanings(&self.catalog, &document, mentioned);
        let content = markup::render(raw, &document, |index| {
            if let Some(label) = meanings[index].and_then(|number| self.label(number)) {
                return Shown::Ref(label);
            }
            // Whatever is not a visible ref shows what is written and nothing else: whether
            // a ref of that path exists elsewhere must not show.
            match &document.references[index].segments {
                Some(segments) => Shown::Pending(
                    segments
                        .last()
                        .map_or_default(|segment| segment.name.clone()),
                ),
                None => Shown::Literal,
            }
        });
        let mut seen = HashSet::new();
        let tags: Vec<Label> = document
            .references
            .iter()
            .enumerate()
            .filter(|(_, reference)| reference.form == Form::Tag)
            .filter_map(|(index, _)| meanings[index])
            .filter(|number| seen.insert(*number))
            .filter_map(|number| self.label(number))
            .collect();
        (!content.is_empty() || !tags.is_empty()).then_some(GuestText { content, tags })
    }
}
