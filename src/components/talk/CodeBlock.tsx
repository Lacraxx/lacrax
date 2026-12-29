import { useT } from '@verbaly/react';
import { CodeText } from './CodeText';
import { CopyButton } from './CopyButton';
import styles from './CodeBlock.module.css';

// Code that an agent wrote in what it says.
export function CodeBlock({ text, language }: { text: string; language: string }) {
  const t = useT();
  return (
    <div className={styles.block}>
      <div className={styles.bar}>
        <span className="grow truncate">{language}</span>
        <CopyButton text={text} name={t`Copy the code`} />
      </div>
      <pre>
        <code>
          <CodeText text={text} language={language} />
        </code>
      </pre>
    </div>
  );
}
