// The editor of captions and of the texts of refs: completion of refs, what the server will not
// understand underlined, and what saving would create announced.

import { keepPreviousData, useQuery, useQueryClient } from '@tanstack/react-query';
import { lazy, Suspense, useMemo, useState } from 'react';
import { FormattedMessage, useIntl } from 'react-intl';
import { Button } from '../../components/Button';
import { previewText, type RefSuggestion, type TextIssue } from '../../generated';
import { callApi } from '../account/api';
import { useDebounced } from '../library/useDebounced';
import { suggestionsQuery } from '../refs/api';
import { parentHints } from '../refs/refLabels';
import { linkText, refPath, tagText, type Mention } from '../refs/refText';
import { RefTypeDialog } from '../refs/RefTypeDialog';
import { useRefTypes } from '../refs/useRefTypes';
import type { EditorCompletion } from './CodeEditor';
import { mentionedType, replaceMention } from './issues';
import styles from './RefTextEditor.module.css';

const CodeEditor = lazy(() => import('./CodeEditor'));

const PREVIEW_DELAY_MILLISECONDS = 350;

interface RefTextEditorProps {
  label: string;
  value: string;
  autoFocus?: boolean;
  onChange: (value: string) => void;
  onSubmit: () => void;
  onEscape: () => void;
}

export function RefTextEditor({ label, value, onChange, ...properties }: RefTextEditorProps) {
  const intl = useIntl();
  const queryClient = useQueryClient();
  const { nameOf } = useRefTypes();
  const text = useDebounced(value, PREVIEW_DELAY_MILLISECONDS);
  const preview = useQuery({
    queryKey: ['text-preview', text],
    queryFn: ({ signal }) => callApi(previewText({ body: { text }, signal })),
    enabled: text.trim() !== '',
    placeholderData: keepPreviousData,
    staleTime: 10_000,
    gcTime: 30_000,
  });
  // Offsets are those of the text that was read: nothing is marked in another.
  const last = value.trim() !== '' ? preview.data : undefined;
  const current = last?.text.raw === value ? last : null;
  const [newType, setNewType] = useState<string | null>(null);

  const issueMessage = (issue: TextIssue) => {
    switch (issue.code) {
      case 'unknown_ref_type':
        return intl.formatMessage({ id: 'issues.unknownType' });
      case 'ambiguous_ref':
        return intl.formatMessage({ id: 'issues.ambiguous' });
      case 'malformed_ref':
        return intl.formatMessage({ id: 'issues.malformed' });
    }
  };
  const issues = useMemo(
    () =>
      current?.text.issues.map((issue) => ({
        from: issue.start,
        to: issue.end,
        message: issueMessage(issue),
      })) ?? [],
    // The message follows the language, which changes `intl`.
    // eslint-disable-next-line react-hooks/exhaustive-deps
    [current, intl],
  );

  const complete = async (mention: Mention): Promise<EditorCompletion[]> => {
    const { refs } = await queryClient.query(suggestionsQuery(mention.query));
    const hints = parentHints(refs);
    return refs.map((ref: RefSuggestion) => {
      const path = refPath(ref);
      const hint = hints.get(ref.identifier);
      return {
        label: ref.matchedAlias ? `${ref.name} (${ref.matchedAlias})` : ref.name,
        detail: [nameOf(ref.refType), hint].filter(Boolean).join(' · '),
        insert: mention.kind === 'tag' ? tagText(path) : linkText(path),
      };
    });
  };

  return (
    <div className={styles.editor}>
      <Suspense
        fallback={
          <p role="status" className={styles.loading}>
            <FormattedMessage id="common.loading" />
          </p>
        }
      >
        <CodeEditor
          label={label}
          value={value}
          issues={issues}
          complete={complete}
          onChange={onChange}
          {...properties}
        />
      </Suspense>
      <div role="status" className={styles.remarks}>
        {/* What was last said stays until the next answer, so that nothing jumps. */}
        {last && last.text.issues.length > 0 && (
          <ul>
            {last.text.issues.map((issue) => {
              const mention = last.text.raw.slice(issue.start, issue.end);
              const hints = parentHints(issue.candidates);
              return (
                <li key={issue.start}>
                  <span className={styles.issue}>
                    <code>{mention}</code> {issueMessage(issue)}
                  </span>
                  {issue.code === 'unknown_ref_type' && mentionedType(mention) && (
                    <Button
                      onPress={() => {
                        setNewType(mentionedType(mention));
                      }}
                    >
                      <FormattedMessage
                        id="issues.createType"
                        values={{ name: mentionedType(mention) }}
                      />
                    </Button>
                  )}
                  {issue.candidates.map((candidate) => (
                    <Button
                      key={candidate.identifier}
                      // Its position is that of the text that was read.
                      isDisabled={!current}
                      onPress={() => {
                        onChange(
                          value.slice(0, issue.start) +
                            replaceMention(mention, refPath(candidate)) +
                            value.slice(issue.end),
                        );
                      }}
                    >
                      {[candidate.name, hints.get(candidate.identifier)]
                        .filter(Boolean)
                        .join(' · ')}
                    </Button>
                  ))}
                </li>
              );
            })}
          </ul>
        )}
        {last && last.newRefs.length > 0 && (
          <p className={styles.created}>
            <FormattedMessage
              id="issues.willCreate"
              values={{
                count: last.newRefs.length,
                names: last.newRefs
                  .map((ref) =>
                    [...ref.ancestors, ref]
                      .map((step) => `${nameOf(step.refType)}/${step.name}`)
                      .join('/'),
                  )
                  .join(', '),
              }}
            />
          </p>
        )}
      </div>
      {newType !== null && (
        <RefTypeDialog
          initialKey={newType}
          onClose={() => {
            setNewType(null);
            // The text is read again: the type now exists.
            void queryClient.invalidateQueries({ queryKey: ['text-preview'] });
          }}
        />
      )}
    </div>
  );
}
