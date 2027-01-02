import { type ReactElement, useMemo } from 'react';
import Markdown from 'react-markdown';
import remarkGfm from 'remark-gfm';
import { useApp } from '@lacrax/state/context';
import { api } from '@lacrax/lib/api';
import { classes } from '@lacrax/utils/classes';
import { CodeBlock } from './CodeBlock';
import styles from './AgentText.module.css';

interface Node {
  type: string;
  tagName?: string;
  value?: string;
  properties?: { className: string };
  children?: Node[];
}

// The last thing that it is writing, word by word: those that were there already stay as they are.
const byWords = () => (written: Node) => {
  const split = (node: Node) => {
    if (node.tagName === 'pre' || node.tagName === 'code') return;
    node.children = node.children?.flatMap((child): Node[] => {
      split(child);
      if (child.type !== 'text' || !child.value?.trim()) return [child];
      const properties = { className: styles.word! };
      return child.value.split(/(?<=\s)/).map((value) => ({
        type: 'element',
        tagName: 'span',
        properties,
        children: [{ type: 'text', value }],
      }));
    });
  };
  const last = written.children?.findLast((node) => node.type === 'element');
  if (last) split(last);
};

// An agent's formatted text. Links open in the browser, never inside Lacrax.
export function AgentText({
  className,
  isWriting,
  children,
}: {
  className?: string;
  // There is more on its way.
  isWriting?: boolean;
  children: string;
}) {
  const { run } = useApp();
  // Read once: anything that changes in the window would read it all again.
  const written = useMemo(
    () => (
      <Markdown
        remarkPlugins={[remarkGfm]}
        rehypePlugins={isWriting ? [byWords] : undefined}
        disallowedElements={['img']}
        components={{
          a: ({ href, children }) => (
            <a
              href={href}
              data-tip={href}
              onClick={(e) => {
                e.preventDefault();
                if (href) void run(() => api.openLink(href));
              }}
            >
              {children}
            </a>
          ),
          table: ({ children }) => (
            <div className={styles.table}>
              <table>{children}</table>
            </div>
          ),
          // Markdown puts one code element inside, with its language as a class.
          pre: ({ children }) => {
            const { props } = children as ReactElement<{ className?: string; children?: string }>;
            const language = /language-(\S+)/.exec(props.className ?? '')?.[1] ?? '';
            return <CodeBlock text={(props.children ?? '').trimEnd()} language={language} />;
          },
        }}
      >
        {children}
      </Markdown>
    ),
    [run, isWriting, children],
  );
  return <div className={classes(styles.text, 'selectable', className)}>{written}</div>;
}
