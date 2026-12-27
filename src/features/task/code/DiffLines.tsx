import { useT } from '@verbaly/react';
import { UnfoldVertical } from 'lucide-react';
import {
  Fragment,
  type KeyboardEvent,
  memo,
  type ReactNode,
  useMemo,
  useRef,
  useState,
} from 'react';
import { CodeText } from '@lacrax/components/talk/CodeText';
import { useDraft } from '@lacrax/hooks/useDraft';
import type { DiffLine, PlacedComment } from '@lacrax/lib/api';
import { classes } from '@lacrax/utils/classes';
import { CommentBox } from './CommentBox';
import { firstOf, nextOf, type Pair, pairsOf, type Part, partsOf, placeOf } from './diff';
import { LineComment } from './LineComment';
import type { Review } from './useReview';
import styles from './DiffLines.module.css';

const MAX_LINES = 4000;
// Lines around one that somebody says something of.
const AROUND = 3;

const TONES = { '+': styles.added, '-': styles.removed, ' ': '', '@': '' };

// Thousands of lines may be here, and every letter in the box below paints the page again.
export const DiffLines = memo(function DiffLines({
  lines,
  path,
  isTwo,
  comments,
  who,
  review,
  draft,
}: {
  lines: DiffLine[];
  path: string;
  // Before on the left and now on the right.
  isTwo: boolean;
  comments: PlacedComment[];
  who: string;
  review: Review;
  // What is being written of this file is kept by this name.
  draft: string;
}) {
  const t = useT();
  const code = useRef<HTMLDivElement>(null);
  const [asked, setAsked] = useState<ReadonlySet<number>>(new Set());
  const [about, setAbout, leave] = useDraft<{ line: number; code: string } | null>(draft, null);
  const writing = about && (placeOf(lines, about.line, about.code) ?? 0);
  const talked = [...comments.map((x) => x.now), writing].filter((n) => !!n).join(' ');
  const { parts, all } = useMemo(() => {
    const near = talked.split(' ').filter(Boolean).map(Number);
    const isKept = (n: number) => asked.has(n) || near.some((x) => Math.abs(x - n) <= AROUND);
    const kept = lines.flatMap(({ n }, i) => (n !== null && isKept(n) ? [i] : []));
    return firstOf(partsOf(lines, new Set(kept)), MAX_LINES);
  }, [lines, asked, talked]);
  const inSight = new Set(
    parts.flatMap((part) => (part.kind === 'lines' ? part.lines.map(({ n }) => n) : [])),
  );
  // One that was removed has no number, and neither has the line of a comment that lost it.
  const isAstray = (n: number | null) => !n || !inSight.has(n);
  const language = path.split('.').pop()!.toLowerCase();
  const refocus = () => code.current?.focus({ preventScroll: true });

  const said = (some: PlacedComment[], isAstray?: boolean) =>
    some.map((x) => (
      <LineComment
        key={`${x.delivery} ${x.comment.id}`}
        placed={x}
        who={who}
        review={review}
        isAstray={isAstray}
        onLeave={refocus}
      />
    ));
  const box = about && (
    <CommentBox
      who={who}
      draft={`${draft} words`}
      save={(words) => review.add(path, about.line, about.code, words)}
      onClose={() => {
        leave();
        refocus();
      }}
    />
  );
  const under = (n: number | null | undefined): ReactNode =>
    !!n && (
      <>
        {said(comments.filter((x) => x.now === n))}
        {writing === n && box}
      </>
    );
  const more = (part: { from: number; many: number }) => {
    const next = nextOf(part).map((i) => lines[i]!.n!);
    setAsked(new Set([...asked, ...next]));
    refocus();
  };
  const cell = (line: DiffLine | undefined, number: number | null | undefined, canSay: boolean) =>
    line ? (
      <div className={classes(styles.row, TONES[line.sign])}>
        {canSay && line.n !== null && (
          <button
            type="button"
            tabIndex={-1}
            className={styles.add}
            data-line={line.n}
            data-on={writing === line.n || undefined}
            aria-label={t`Comment on line ${line.n}`}
          />
        )}
        <span className={styles.number} aria-hidden>
          {number}
        </span>
        <span className={styles.sign}>{line.sign}</span>
        <CodeText text={line.text} language={language} className={styles.line} />
      </div>
    ) : (
      <div className={styles.nothing} />
    );
  const inOne = (line: DiffLine, i: number) => (
    <Fragment key={i}>
      {cell(line, line.n, true)}
      {under(line.n)}
    </Fragment>
  );
  const inTwo = ([before, now]: Pair, i: number) => (
    <Fragment key={i}>
      <div className={styles.pair}>
        {cell(before, before?.was, false)}
        {cell(now, now?.n, true)}
      </div>
      {under(now?.n)}
    </Fragment>
  );
  const gap = (part: Part & { kind: 'folded' }) => {
    const { many } = part;
    const next = nextOf(part).length;
    if (!many) return <div className={styles.cut} />;
    return (
      <button type="button" className={styles.gap} onClick={() => more(part)}>
        <UnfoldVertical size={13} aria-hidden />
        {next < many
          ? t`See ${next} more lines, of ${many}`
          : t`See {${many} | one: # more line | other: # more lines}`}
      </button>
    );
  };
  // From one line to another with the arrows: with Enter, something is said of it.
  const onKeyDown = (e: KeyboardEvent<HTMLDivElement>) => {
    const step = { ArrowDown: 1, ArrowUp: -1 }[e.key];
    const from = e.target as HTMLElement;
    if (!step || (from !== e.currentTarget && !from.dataset.line)) return;
    const buttons = [...e.currentTarget.querySelectorAll<HTMLElement>('[data-line]')];
    const next = buttons[buttons.indexOf(from) + step];
    if (!next) return;
    e.preventDefault();
    next.focus();
  };

  return (
    <div
      ref={code}
      className={classes(styles.code, 'code selectable')}
      tabIndex={0}
      role="region"
      aria-label={t`Changes in ${path}`}
      aria-description={t`The arrows go through its lines, and Enter comments one`}
      onKeyDown={onKeyDown}
      onClick={(e) => {
        const n = Number((e.target as HTMLElement).dataset.line);
        if (n) setAbout({ line: n, code: lines.find((x) => x.n === n)!.text });
      }}
    >
      <div className={isTwo ? styles.two : styles.one}>
        {said(
          comments.filter((x) => isAstray(x.now)),
          true,
        )}
        {writing !== null && isAstray(writing) && box}
        {parts.map((part) => (
          <Fragment key={part.from}>
            {part.kind === 'folded'
              ? gap(part)
              : isTwo
                ? pairsOf(part.lines).map(inTwo)
                : part.lines.map(inOne)}
          </Fragment>
        ))}
        {all > MAX_LINES && (
          <p className={classes(styles.rest, 'muted')}>
            {t`Showing ${MAX_LINES} lines of ${all}. Open the rest in your editor.`}
          </p>
        )}
      </div>
    </div>
  );
});
