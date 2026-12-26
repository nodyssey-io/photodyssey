//! The directories of the library, with the number of items in each.

use std::collections::{BTreeMap, BTreeSet};

use super::{Library, LibraryError};
use crate::indexing::path_from_bytes;

#[derive(Debug, Default)]
pub struct FolderNode {
    /// Items with a file in this directory or below it.
    pub count: u64,
    pub children: BTreeMap<String, FolderNode>,
}

pub struct SourceFolder {
    /// The identifier of the source directory.
    pub identifier: String,
    pub name: String,
    pub folder: FolderNode,
}

impl FolderNode {
    /// Counts one item once in every directory that holds one of its files.
    fn add(&mut self, directories: &BTreeSet<Vec<&str>>) {
        let mut counted: BTreeSet<&[&str]> = BTreeSet::new();
        for directory in directories {
            for depth in 0..=directory.len() {
                let above = &directory[..depth];
                if counted.insert(above) {
                    let node = above.iter().fold(&mut *self, |node, name| {
                        node.children.entry((*name).to_owned()).or_default()
                    });
                    node.count += 1;
                }
            }
        }
    }
}

/// The names of the directories above a file; those that are not valid text cannot be
/// named in an address, and stop the path there.
fn directories_of(path: &[u8]) -> Vec<&str> {
    let mut names: Vec<&[u8]> = path.split(|&byte| byte == b'/').collect();
    names.pop();
    names
        .into_iter()
        .map_while(|name| std::str::from_utf8(name).ok())
        .collect()
}

impl Library {
    /// The source directories that have items, and what is inside them.
    pub async fn folders(&self) -> Result<Vec<SourceFolder>, LibraryError> {
        let places = self.database.list_item_places().await?;
        let mut trees: BTreeMap<&str, FolderNode> = BTreeMap::new();
        for one_item in places.chunk_by(|first, next| first.0 == next.0 && first.2 == next.2) {
            let Some((source, _, _)) = one_item.first() else {
                continue;
            };
            let directories = one_item
                .iter()
                .map(|(_, path, _)| directories_of(path))
                .collect();
            trees.entry(source).or_default().add(&directories);
        }
        Ok(self
            .database
            .list_source_directories()
            .await?
            .into_iter()
            .filter_map(|record| {
                let identifier = record.identifier.to_string();
                let folder = trees.remove(identifier.as_str())?;
                let path = path_from_bytes(&record.path);
                let name = path.file_name().unwrap_or(path.as_os_str());
                Some(SourceFolder {
                    identifier,
                    name: name.to_string_lossy().into_owned(),
                    folder,
                })
            })
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_item_counts_once_in_each_directory() {
        let mut root = FolderNode::default();
        let places: [&[u8]; 3] = [b"a/b/one.jpg", b"a/copy.jpg", b"other.jpg"];
        root.add(&places.into_iter().map(directories_of).collect());

        assert_eq!(root.count, 1);
        assert_eq!(root.children["a"].count, 1);
        assert_eq!(root.children["a"].children["b"].count, 1);
    }
}
