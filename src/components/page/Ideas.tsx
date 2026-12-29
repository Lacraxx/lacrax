import { ArrowRight, type LucideIcon } from 'lucide-react';
import { type ReactNode, useId } from 'react';
import styles from './Ideas.module.css';

// Into the box. With `all`, those it can take the place of.
export type Write = (text: string, all: string[]) => void;

// Under a box where nothing was asked yet: what to begin with, for who does not know.
export function Ideas({ title, children }: { title: string; children: ReactNode }) {
  const id = useId();
  return (
    <section className={styles.ideas} aria-labelledby={id}>
      <h2 id={id}>{title}</h2>
      {children}
    </section>
  );
}

// A way to begin, with what comes of it.
export function Way({
  icon: Icon,
  name,
  about,
  onChoose,
}: {
  icon: LucideIcon;
  name: string;
  about: string;
  onChoose: () => void;
}) {
  return (
    <button type="button" className={styles.way} onClick={onChoose}>
      <span className={styles.tile} aria-hidden>
        <Icon size={16} />
      </span>
      <b>{name}</b>
      <small>{about}</small>
      <ArrowRight size={16} className={styles.go} aria-hidden />
    </button>
  );
}

// Words that go to the box as they are, to change them there.
export function Phrases({ all, write }: { all: string[]; write: Write }) {
  return all.map((text) => (
    <button key={text} type="button" className={styles.phrase} onClick={() => write(text, all)}>
      {text}
    </button>
  ));
}
