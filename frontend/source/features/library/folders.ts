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

export interface FoundFolder {
  key: string;
  name: string;
  count: number;
  /** The names of the folders above, the nearest first. */
  parents: string;
}

const folded = (text: string) => text.normalize('NFD').replace(/\p{M}/gu, '').toLowerCase();

/** The folders whose own name holds the text, ignoring case and accents. */
export function searchFolders(
  folders: readonly FolderNode[],
  text: string,
  limit = 20,
): FoundFolder[] {
  const wanted = folded(text.trim());
  if (!wanted) return [];
  const found: FoundFolder[] = [];
  const visit = (list: readonly FolderNode[], above: readonly string[]) => {
    for (const { key, name, count, children } of list) {
      if (found.length >= limit) return;
      if (folded(name).includes(wanted)) {
        found.push({ key, name, count, parents: above.join(', ') });
      }
      visit(children, [name, ...above]);
    }
  };
  visit(folders, []);
  return found;
}
