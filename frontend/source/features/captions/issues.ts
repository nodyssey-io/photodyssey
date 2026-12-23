// Reading what the server points at in a text, to offer a way out.

/** The type written in a mention that names none that exists. */
export function mentionedType(mention: string): string {
  const path = mention.replace(/^#?\[\[|^#/, '');
  return (/^(?:\\.|[^\\/\]|])*/.exec(path)?.[0] ?? '').replace(/\\(.)/g, '$1');
}

/** The same mention, naming this path instead: link or tag, and label, are kept. */
export function replaceMention(mention: string, path: string): string {
  const bracketed = /^(#?\[\[)(.*?)((?<!\\)\|.*?)?\]\]$/s.exec(mention);
  if (bracketed) return `${bracketed[1] ?? '[['}${path}${bracketed[3] ?? ''}]]`;
  return mention.startsWith('#') ? `#[[${path}]]` : `[[${path}]]`;
}
