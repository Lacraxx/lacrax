import {
  type ChangeEvent,
  type KeyboardEvent,
  type SyntheticEvent,
  useId,
  useRef,
  useState,
} from 'react';
import { flushSync } from 'react-dom';
import { useLoad } from '@lacrax/hooks/useLoad';
import type { Prompt } from '@lacrax/lib/api';
import { filesLike, mentionOf, namingAt } from '@lacrax/utils/mentions';

// The files of where it works, which are asked for once one is being named.
export interface Files {
  // What keeps them apart from those of another place.
  of: string;
  ask: () => Promise<string[]>;
  // Those that go first.
  changed?: string[];
}

// Naming a file with an @ in what is being written: which ones fit, and what each key does then.
export function useMentions(prompt: Prompt, onChange: (prompt: Prompt) => void, files?: Files) {
  const id = useId();
  const field = useRef<HTMLTextAreaElement>(null);
  const { text } = prompt;
  // Up to where the person has just written: going through the text opens nothing.
  const [end, setEnd] = useState<number>();
  // The @ whose list was closed with Escape.
  const [left, setLeft] = useState<number>();
  const [at, setAt] = useState(0);
  const now = files && end !== undefined ? namingAt(text, end) : null;
  const naming = now?.from === left ? null : now;
  const all = useLoad(
    naming && files ? files.of : '',
    async () => (naming && files ? files.ask() : []),
    'files',
  );
  const found = naming && all.data ? filesLike(all.data, naming.words, files?.changed) : [];
  const chosen = Math.min(at, found.length - 1);

  const write = (next: string, caret: number) => {
    flushSync(() => onChange({ ...prompt, text: next }));
    field.current?.focus();
    field.current?.setSelectionRange(caret, caret);
  };
  const choose = (path: string) => {
    if (!naming) return;
    const before = text.slice(0, naming.from) + mentionOf(path);
    const after = text.slice(end);
    write(`${before}${after.startsWith(' ') ? '' : ' '}${after}`, before.length + 1);
    setEnd(undefined);
  };
  // With no @ written yet: one more word, after all that is there.
  const begin = () => {
    const next = `${text}${text && !/\s$/.test(text) ? ' ' : ''}@`;
    write(next, next.length);
    setEnd(next.length);
    setAt(0);
  };
  // Whether the key was for the list, and for nothing else.
  const takes = (e: KeyboardEvent) => {
    if (!found.length || e.nativeEvent.isComposing) return false;
    const step = { ArrowDown: 1, ArrowUp: -1 }[e.key];
    if (step) setAt((chosen + step + found.length) % found.length);
    else if ((e.key === 'Enter' || e.key === 'Tab') && !e.shiftKey) choose(found[chosen]!);
    else if (e.key === 'Escape') setLeft(naming?.from);
    else return false;
    e.preventDefault();
    return true;
  };
  return {
    list: { id, found, chosen, onChoose: choose },
    begin,
    takes,
    onWrite: ({ target }: ChangeEvent<HTMLTextAreaElement>) => {
      const caret = target.selectionEnd;
      setEnd(caret);
      setAt(0);
      if (namingAt(target.value, caret)?.from !== left) setLeft(undefined);
    },
    field: {
      ref: field,
      'aria-autocomplete': files && ('list' as const),
      'aria-controls': found.length ? id : undefined,
      'aria-activedescendant': found.length ? `${id}-${chosen}` : undefined,
      onSelect: ({ currentTarget: x }: SyntheticEvent<HTMLTextAreaElement>) => {
        if (x.selectionStart !== end || x.selectionEnd !== end) setEnd(undefined);
      },
      // With the person in another window, this is still where they write.
      onBlur: ({ currentTarget: x }: SyntheticEvent) => {
        if (document.activeElement !== x) setEnd(undefined);
      },
    },
  };
}
