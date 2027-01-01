import { useT } from '@verbaly/react';
import {
  Ban,
  Blocks,
  Bot,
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
import type { Verb } from '@lacrax/lib/api';
import type { T } from '@lacrax/lib/i18n';
import { ChangeCount } from '@lacrax/features/task/code/ChangeCount';
import { classes } from '@lacrax/utils/classes';
import { formatSeconds } from '@lacrax/utils/format';
import { isChange, lastLine, type Step, toldOf } from '@lacrax/utils/turns';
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

// All there is to read of it: what was asked for, if it has many lines, and what came back.
function outputOf(t: T, { text, result, live, unfinished }: Step) {
  const came =
    result ||
    (live ? t`No result yet.` : unfinished ? t`It was stopped before it ended.` : t`No output.`);
  return [text.includes('\n') && text, came].filter(Boolean).join('\n\n');
}

// What the agent did, in words, with its letters beside and how it ended. It opens to tell it all.
export function ConversationAction({
  step,
  isToldNext,
  onOpenFile,
}: {
  step: Step;
  // Why it was denied is said in the one after it, which is of the same request.
  isToldNext: boolean;
  // To its changes. Without it, there are none of that file.
  onOpenFile?: () => void;
}) {
  const t = useT();
  const { verb, text, denied, error } = step;
  const Icon = denied ? Ban : ICONS[verb ?? 'use'];
  const { words, code } = toldOf(t, step);
  const end = lastLine(step);

  const inside = (
    <>
      <Icon size={15} aria-hidden />
      <span className={classes(styles.verb, 'truncate')}>{words}</span>
      <span className="code truncate muted" data-tip={text}>
        {code}
      </span>
      <span className={styles.end}>
        <HowItEnded step={step} end={end} />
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
function HowItEnded({ step, end }: { step: Step; end: string }) {
  const t = useT();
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
