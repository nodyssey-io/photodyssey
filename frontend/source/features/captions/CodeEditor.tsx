// CodeMirror, loaded on demand. It lives in a shadow root: its styles then go into an adopted
// style sheet, where in the document it would add a style element the security policy refuses.

import {
  autocompletion,
  completionKeymap,
  completionStatus,
  startCompletion,
} from '@codemirror/autocomplete';
import { defaultKeymap, history, historyKeymap } from '@codemirror/commands';
import { EditorState, StateEffect, StateField } from '@codemirror/state';
import { Decoration, EditorView, keymap, type DecorationSet } from '@codemirror/view';
import { useEffect, useRef, useState } from 'react';
import { mentionBefore, type Mention } from '../refs/refText';

export interface EditorCompletion {
  label: string;
  detail: string;
  /** What replaces the mention being typed. */
  insert: string;
}

export interface EditorIssue {
  from: number;
  to: number;
  message: string;
}

export interface CodeEditorProps {
  value: string;
  label: string;
  autoFocus?: boolean;
  onChange: (value: string) => void;
  onSubmit: () => void;
  onEscape: () => void;
  complete: (mention: Mention) => Promise<EditorCompletion[]>;
  issues: readonly EditorIssue[];
}

const showIssues = StateEffect.define<readonly EditorIssue[]>();

const issueMarks = StateField.define<DecorationSet>({
  create: () => Decoration.none,
  update(marks, transaction) {
    let next = marks.map(transaction.changes);
    for (const effect of transaction.effects) {
      if (!effect.is(showIssues)) continue;
      const length = transaction.state.doc.length;
      next = Decoration.set(
        effect.value
          .filter((issue) => issue.from < issue.to && issue.to <= length)
          .map((issue) =>
            Decoration.mark({
              class: 'cm-issue',
              attributes: { title: issue.message },
            }).range(issue.from, issue.to),
          ),
        true,
      );
    }
    return next;
  },
  provide: (field) => EditorView.decorations.from(field),
});

const theme = EditorView.theme({
  '&': {
    border: '1px solid var(--color-control-border)',
    borderRadius: 'var(--radius)',
    background: 'var(--color-input)',
    color: 'var(--color-text)',
  },
  '&.cm-focused': { outline: '2px solid var(--color-focus)', outlineOffset: '-1px' },
  '.cm-scroller': { fontFamily: 'inherit', lineHeight: '1.45', maxHeight: '14rem' },
  '.cm-content': { minHeight: '5rem', padding: '0.4rem 0', caretColor: 'var(--color-text)' },
  '.cm-line': { padding: '0 0.5rem' },
  '@media (pointer: coarse)': { '.cm-content': { fontSize: '1rem' } },
  '.cm-issue': {
    textDecoration: 'underline wavy var(--color-error)',
    textUnderlineOffset: '3px',
  },
  '.cm-tooltip': {
    border: '1px solid var(--color-divider)',
    borderRadius: 'var(--radius)',
    background: 'var(--color-raised)',
    color: 'var(--color-text)',
    boxShadow: 'var(--shadow)',
  },
  '.cm-tooltip.cm-tooltip-autocomplete > ul': {
    fontFamily: 'inherit',
    maxWidth: 'min(20rem, 90vw)',
  },
  '.cm-tooltip.cm-tooltip-autocomplete > ul > li': {
    padding: '0.3rem 0.5rem',
    minHeight: 'var(--control-height)',
    display: 'flex',
    alignItems: 'center',
    gap: '0.5rem',
  },
  '.cm-tooltip-autocomplete ul li[aria-selected]': {
    background: 'var(--color-accent)',
    color: 'var(--color-on-accent)',
  },
  '.cm-completionDetail': { fontStyle: 'normal', opacity: '0.75', marginLeft: 'auto' },
  '.cm-completionIcon': { display: 'none' },
});

export default function CodeEditor(properties: CodeEditorProps) {
  const [host, setHost] = useState<HTMLDivElement | null>(null);
  const view = useRef<EditorView | null>(null);
  // The editor is made once: what it calls is read when it calls.
  const latest = useRef(properties);
  useEffect(() => {
    latest.current = properties;
  });

  useEffect(() => {
    if (!host) return;
    const root = host.shadowRoot ?? host.attachShadow({ mode: 'open' });
    const editor = new EditorView({
      root,
      parent: root,
      state: EditorState.create({
        doc: latest.current.value,
        extensions: [
          history(),
          autocompletion({
            override: [
              async (context) => {
                const line = context.state.doc.lineAt(context.pos);
                const mention = mentionBefore(line.text.slice(0, context.pos - line.from));
                if (!mention) return null;
                const options = await latest.current.complete(mention);
                if (context.aborted || options.length === 0) return null;
                return {
                  from: line.from + mention.from,
                  // The server has already filtered and ordered them.
                  filter: false,
                  options: options.map((option) => ({
                    label: option.label,
                    detail: option.detail,
                    apply: option.insert,
                  })),
                };
              },
            ],
          }),
          keymap.of([
            ...completionKeymap,
            {
              key: 'Mod-Enter',
              run: () => {
                latest.current.onSubmit();
                return true;
              },
            },
            ...historyKeymap,
            ...defaultKeymap,
          ]),
          EditorView.lineWrapping,
          EditorView.contentAttributes.of({
            'aria-label': latest.current.label,
            'aria-multiline': 'true',
            autocapitalize: 'sentences',
            spellcheck: 'true',
          }),
          EditorView.updateListener.of((update) => {
            if (!update.docChanged) return;
            latest.current.onChange(update.state.doc.toString());
            // Typing `[[` or `#` asks at once, the punctuation alone being no word.
            if (completionStatus(update.state) === null) {
              const position = update.state.selection.main.head;
              const line = update.state.doc.lineAt(position);
              const typed = update.transactions.some((each) => each.isUserEvent('input.type'));
              if (typed && mentionBefore(line.text.slice(0, position - line.from))) {
                startCompletion(update.view);
              }
            }
          }),
          issueMarks,
          theme,
        ],
      }),
    });
    view.current = editor;
    if (latest.current.autoFocus) {
      editor.dispatch({ selection: { anchor: editor.state.doc.length } });
      editor.focus();
    }
    return () => {
      view.current = null;
      editor.destroy();
    };
  }, [host]);

  const { value, issues } = properties;
  useEffect(() => {
    const editor = view.current;
    if (!editor || editor.state.doc.toString() === value) return;
    editor.dispatch({ changes: { from: 0, to: editor.state.doc.length, insert: value } });
  }, [value]);
  useEffect(() => {
    view.current?.dispatch({ effects: showIssues.of(issues) });
  }, [issues, host]);

  return (
    // Keys come from the text inside, which takes the focus and has the name.
    // eslint-disable-next-line jsx-a11y/no-static-element-interactions
    <div
      ref={setHost}
      data-editor
      onKeyDown={(event) => {
        if (event.key !== 'Escape') return;
        // The dialog or sheet around would close, and what was typed would go with it.
        event.stopPropagation();
        // Escape has first closed the list of completions.
        if (!event.nativeEvent.defaultPrevented) latest.current.onEscape();
      }}
    />
  );
}
