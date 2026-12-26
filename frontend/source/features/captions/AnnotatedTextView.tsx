// A text of the API, rendered from its tree: never as HTML.

import { createContext, useContext, type ReactNode } from 'react';
import { FormattedMessage } from 'react-intl';
import type { ContentNode } from '../../generated';
import type { ShownRefLabel } from '../library/source';
import { RefLinkButton } from '../refs/RefLinkButton';
import styles from './AnnotatedTextView.module.css';

/** Only addresses that cannot run anything become links. */
const SAFE_ADDRESS = /^(https?:|mailto:)/i;

type RenderRef = (refNode: ShownRefLabel, label: string | undefined) => ReactNode;

/** How each ref linked in the text is shown, when not as a plain link. */
const RefRenderer = createContext<RenderRef | undefined>(undefined);

function nodes(list: readonly ContentNode[]): ReactNode {
  return list.map((node, position) => <Node key={position} node={node} />);
}

function Node({ node }: { node: ContentNode }): ReactNode {
  const renderRef = useContext(RefRenderer);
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
        renderRef?.(node.refNode, node.label ?? undefined) ?? (
          <RefLinkButton refNode={node.refNode}>{node.label ?? undefined}</RefLinkButton>
        )
      );
  }
}

/** The content, then the tags, which the content leaves out. */
export function AnnotatedTextView({
  text,
  renderRef,
}: {
  /** Guests are told of no issues. */
  text: { content: readonly ContentNode[]; tags: readonly ShownRefLabel[]; issues?: unknown[] };
  renderRef?: RenderRef;
}) {
  return (
    <div className={styles.text}>
      <RefRenderer.Provider value={renderRef}>{nodes(text.content)}</RefRenderer.Provider>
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
