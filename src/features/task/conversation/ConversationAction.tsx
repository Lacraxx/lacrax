import { useT } from '@verbaly/react';
import {
  Ban,
  Blocks,
  Bot,
  ChevronRight,
  Eye,
  FilePlus,
  Globe,
  ListTodo,
  LoaderCircle,
  Pencil,
  Search,
  SquareTerminal,
  Trash2,
} from 'lucide-react';
import type { ReactNode } from 'react';
import type { Verb } from '@lacrax/lib/api';
import type { T } from '@lacrax/lib/i18n';
import { ChangeCount } from '@lacrax/features/task/code/ChangeCount';
import { classes } from '@lacrax/utils/classes';
import { fileName, formatSeconds } from '@lacrax/utils/format';
import { OF_A_FILE, verbFor } from '@lacrax/utils/tasks';
import { isChange, lastLine, type Step, summaryOf } from '@lacrax/utils/turns';
import styles from './ConversationAction.module.css';

const ICONS: Record<Verb, typeof Eye> = {
  read: Eye,
  edit: Pencil,
  write: FilePlus,
  delete: Trash2,
  run: SquareTerminal,
  search: Search,
  open: Globe,
  delegate: Bot,
  use: Blocks,
  propose: ListTodo,
};

// What the person decided is told as theirs, once it is over: it is where they look for it later.
const saidOf = (t: T, step: Step) =>
  step.denied === 'person'
    ? t`You denied`
    : step.allowed && !step.live && !step.unfinished
      ? t`You allowed`
      : verbFor(t, step);

// All there is to read of it: what was asked for, if it has many lines, and what came back.
function outputOf(t: T, { text, result, live, unfinished }: Step) {
  const came =
    result ||
    (live ? t`No result yet.` : unfinished ? t`It was stopped before it ended.` : t`No output.`);
  return [text.includes('\n') && text, came].filter(Boolean).join('\n\n');
}

// What the agent did, on what and how it ended. It opens to tell the whole of it.
export function ConversationAction({
  step,
  asks,
  isToldNext,
  onOpenFile,
}: {
  step: Step;
  // It waits for the person to allow it.
  asks: boolean;
  // Why it was denied is said in the one after it, which is of the same request.
  isToldNext: boolean;
  // To its changes. Without it, there are none of that file.
  onOpenFile?: () => void;
}) {
  const t = useT();
  const { verb, text, denied, error } = step;
  const kind = verb ?? 'use';
  const Icon = denied ? Ban : ICONS[kind];
  const [line = ''] = text.split('\n');
  const name = OF_A_FILE.includes(kind) ? fileName(line) : line;
  const folder = line.slice(0, line.length - name.length);
  const end = lastLine(step);

  const inside = (
    <>
      <Icon size={15} aria-hidden />
      <span className={styles.verb}>{asks ? t`Asks` : saidOf(t, step)}</span>
      <span className="code truncate" data-tip={text}>
        {folder && <span className="muted">{folder}</span>}
        {name}
      </span>
      <span className={styles.end}>
        <HowItEnded step={step} asks={asks} end={end} />
      </span>
    </>
  );

  if (denied)
    return (
      <>
        <div className={styles.line}>{inside}</div>
        {!isToldNext && <WhyDenied step={step} />}
      </>
    );
  if (isChange(step) && onOpenFile)
    return (
      <button type="button" className={styles.line} onClick={onOpenFile}>
        {inside}
      </button>
    );
  return (
    <>
      <details>
        <summary className={styles.line}>{inside}</summary>
        <pre className={classes(styles.output, 'code selectable')}>
          <Missing step={step} />
          {outputOf(t, step)}
        </pre>
      </details>
      {error && end && <p className={classes(styles.why, 'code selectable')}>{end}</p>}
    </>
  );
}

// At the end of its line. What went well says nothing there, except for a command.
function HowItEnded({ step, asks, end }: { step: Step; asks: boolean; end: string }) {
  const t = useT();
  if (asks) return <b className="brand-text">{t`Waits for your permission`}</b>;
  if (step.live) return <LoaderCircle size={14} className="spin" aria-label={t`Running`} />;
  if (step.unfinished) return t`It did not finish`;
  if (step.denied) return step.denied === 'time' && t`Denied`;
  const { error, lines, took } = step;
  // Under a second, nobody waited for it.
  const seconds = Math.floor((took ?? 0) / 1000);
  return (
    <>
      {error ? (
        <b className="red">{t`Failed`}</b>
      ) : lines ? (
        lines.added + lines.removed > 0 && <ChangeCount {...lines} />
      ) : (
        step.verb === 'run' && end && <span className="truncate">{end}</span>
      )}
      {seconds > 0 && <span className={styles.took}>{formatSeconds(t, seconds)}</span>}
    </>
  );
}

// What is not here of a long output. Without this, it would be read as if it were all of it.
function Missing({ step: { left_out, is_cut } }: { step: Step }) {
  const t = useT();
  if (!left_out && !is_cut) return null;
  return (
    <span className={styles.missing}>
      {is_cut
        ? t`It was too long, and only its start is here.`
        : t`{${left_out} | one: There was # more line before | other: There were # more lines before}`}
    </span>
  );
}

function WhyDenied({ step: { denied, result } }: { step: Step }) {
  const t = useT();
  if (denied === 'time')
    return (
      <p className={classes(styles.note, 'muted')}>
        {t`Nobody answered in time, so it was denied.`}
      </p>
    );
  return result && <p className={classes(styles.reply, 'selectable')}>{result}</p>;
}

// What it read or searched in a row, in one line that opens.
export function LookedAt({ steps, children }: { steps: Step[]; children: ReactNode }) {
  const t = useT();
  const now = steps.find((step) => step.live);
  return (
    <details>
      <summary className={styles.line}>
        <Eye size={15} aria-hidden />
        <span className="truncate muted">
          {now ? `${verbFor(t, now)} ${now.text}` : <Summary of={summaryOf(t, steps)} plain />}
        </span>
        <ChevronRight size={14} className={styles.chevron} aria-hidden />
        {now && (
          <span className={styles.end}>
            <LoaderCircle size={14} className="spin" aria-label={t`Running`} />
          </span>
        )}
      </summary>
      <div className={styles.inside}>{children}</div>
    </details>
  );
}

export function Summary({ of, plain }: { of: ReturnType<typeof summaryOf>; plain?: boolean }) {
  return of.map(({ text, isName }, i) =>
    isName && !plain ? (
      <span key={i} className={styles.name}>
        {text}
      </span>
    ) : (
      text
    ),
  );
}
