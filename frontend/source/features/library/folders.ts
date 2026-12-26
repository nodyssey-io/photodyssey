import type { FolderNode } from '../../generated';

/** The names from the source directory down to a folder; empty while it is not found. */
export function folderPath(folders: readonly FolderNode[], key: string): string[] {
  for (const folder of folders) {
    if (folder.key === key) return [folder.name];
    if (key.startsWith(`${folder.key}/`)) {
      const below = folderPath(folder.children, key);
      return below.length > 0 ? [folder.name, ...below] : [];
    }
  }
  return [];
}

/** The entries to expand so that the chosen one can be seen. */
export function folderAncestors(chosen: string): string[] {
  const names = chosen.split('/');
  return names.slice(1).map((_, depth) => names.slice(0, depth + 1).join('/'));
}
