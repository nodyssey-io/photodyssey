// A text of the API, rendered from its tree: never as HTML.

import { createContext, useContext, type ReactNode } from 'react';
import { FormattedMessage } from 'react-intl';
import type { ContentNode } from '../../generated';
import type { ShownRefLabel } from '../library/source';
import { RefLinkButton } from '../refs/RefLinkButton';
import styles from './AnnotatedTextView.module.css';

/** Only addresses that cannot run anything become links. */
const SAFE_ADDRESS = /^(https?:|mailto:)/i;

/** What follows each ref linked in the text; nothing unless asked for. */
const AfterRef = createContext<((refNode: ShownRefLabel) => ReactNode) | undefined>(undefined);

function nodes(list: readonly ContentNode[]): ReactNode {
  return list.map((node, position) => <Node key={position} node={node} />);
}

function Node({ node }: { node: ContentNode }): ReactNode {
  const afterRef = useContext(AfterRef);
  switch (node.kind) {
    case 'paragraph':
      return <p>{nodes(node.children)}</p>;
    case 'text':
      return node.text;
    case 'lineBreak':
      return <br />;
    case 'emphasis':
      return <em>{nodes(node.children)}</em>;
    case 'strong':
      return <strong>{nodes(node.children)}</strong>;
    case 'list': {
      const items = node.items.map((item, position) => <li key={position}>{nodes(item)}</li>);
      return node.ordered ? <ol>{items}</ol> : <ul>{items}</ul>;
    }
    case 'webLink':
      return SAFE_ADDRESS.test(node.address) ? (
        <a href={node.address} target="_blank" rel="noopener noreferrer">
          {nodes(node.children)}
        </a>
      ) : (
        nodes(node.children)
      );
    case 'refLink':
      return (
        <>
          <RefLinkButton refNode={node.refNode}>{node.label ?? undefined}</RefLinkButton>
          {afterRef?.(node.refNode)}
        </>
      );
  }
}

/** The content, then the tags, which the content leaves out. */
export function AnnotatedTextView({
  text,
  afterRef,
}: {
  /** Guests are told of no issues. */
  text: { content: readonly ContentNode[]; tags: readonly ShownRefLabel[]; issues?: unknown[] };
  afterRef?: (refNode: ShownRefLabel) => ReactNode;
}) {
  return (
    <div className={styles.text}>
      <AfterRef.Provider value={afterRef}>{nodes(text.content)}</AfterRef.Provider>
      {text.tags.length > 0 && (
        <ul className={styles.tags}>
          {text.tags.map((tag) => (
            <li key={tag.identifier}>
              <RefLinkButton refNode={tag}>{'#'.concat(tag.name)}</RefLinkButton>
            </li>
          ))}
        </ul>
      )}
      {text.issues && text.issues.length > 0 && (
        <p className={styles.issues}>
          <FormattedMessage id="captions.unrecognised" values={{ count: text.issues.length }} />
        </p>
      )}
    </div>
  );
}
