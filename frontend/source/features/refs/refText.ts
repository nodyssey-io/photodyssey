// What is inserted in a text to mention a ref (section 3.1). The backend alone reads it back.

export interface PathStep {
  refType: string;
  name: string;
}

export function escapeName(name: string): string {
  return name.replace(/[\\/|\]]/g, '\\$&');
}

/** The full path: a type and a name for each ancestor, from the root, then for the ref. */
export function refPath(ref: PathStep & { ancestors: readonly PathStep[] }): string {
  return [...ref.ancestors, ref]
    .map((step) => `${step.refType}/${escapeName(step.name)}`)
    .join('/');
}

export const linkText = (path: string) => `[[${path}]]`;

/**
 * A tag ends at white space, or at punctuation followed by white space: only a path with neither
 * space nor bracket, ending in a letter or a digit, can do without brackets.
 */
export function tagText(path: string): string {
  return /^[^\s[\]#]*[\p{L}\p{N}]$/u.test(path) ? `#${path}` : `#[[${path}]]`;
}

export interface Mention {
  kind: 'link' | 'tag';
  /** Where the text to replace begins. */
  from: number;
  /** What has been typed of the ref. */
  query: string;
}

/** The mention being typed just before the cursor, if any. */
export function mentionBefore(line: string): Mention | null {
  const link = /(#?)\[\[([^\][|]*(?:\\[\]|[\\/][^\][|]*)*)$/.exec(line);
  if (link) {
    const tag = link[1] === '#';
    return { kind: tag ? 'tag' : 'link', from: link.index, query: unescapeQuery(link[2] ?? '') };
  }
  const tag = /(^|\s)#([^\s#[\]]*)$/.exec(line);
  if (tag) {
    const from = tag.index + (tag[1]?.length ?? 0);
    return { kind: 'tag', from, query: unescapeQuery(tag[2] ?? '') };
  }
  return null;
}

/** Escapes mean nothing to the search. */
function unescapeQuery(query: string): string {
  return query.replace(/\\([\\/|\]])/g, '$1');
}
