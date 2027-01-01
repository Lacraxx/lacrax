import { useT } from '@verbaly/react';
import {
  type ReactNode,
  useEffect,
  useEffectEvent,
  useId,
  useLayoutEffect,
  useRef,
  useState,
} from 'react';
import type { Prompt } from '@lacrax/lib/api';
import { classes } from '@lacrax/utils/classes';
import { AttachedImages } from './AttachedImages';
import { AttachedList } from './AttachedList';
import { AttachMenu } from './AttachMenu';
import { DictateButton } from './DictateButton';
import { DictationBar } from './DictationBar';
import { MentionList } from './MentionList';
import { useAttach } from './useAttach';
import { useDictation } from './useDictation';
import { type Files, useMentions } from './useMentions';
import styles from './Composer.module.css';

const without = <One,>(all: One[], at: number) => all.filter((_, i) => i !== at);

// Where the person writes. Its frame, and what is chosen or pressed in it, are of its holder.
export function Composer({
  prompt,
  onChange,
  send,
  label,
  placeholder,
  tail,
  notice,
  onlyText,
  folder,
  files,
  tall,
  above,
  strip,
  tools,
  instead,
  gauge,
  onDictate,
  after,
}: {
  prompt: Prompt;
  onChange: (p: Prompt) => void;
  // With Enter. Where a key must send nothing, Enter is a new line.
  send?: () => void;
  label: string;
  placeholder: string;
  // What sending it does, while there is something to send.
  tail?: string;
  // The same, also before there is anything.
  notice?: string;
  // Nothing can go with what is written.
  onlyText?: boolean;
  // What is read of a folder, where it is not all of it.
  folder?: string;
  // Those that can be named with an @. With no project, there are none.
  files?: Files;
  tall?: boolean;
  // What goes with it and was not attached here.
  above?: ReactNode;
  // What opens between what is written and its menus.
  strip?: ReactNode;
  // Where it works, who does it and how: the menus of what can be chosen here.
  tools?: ReactNode;
  // What takes the place of those menus while the person is at something else in the box.
  instead?: ReactNode;
  // Before what sends it: how full its conversation is.
  gauge?: ReactNode;
  // The person begins to speak, and needs all of the box.
  onDictate?: () => void;
  // At the end: what sends it. While the person speaks, first it is all written down.
  after?: (send: () => void, isSpeaking: boolean) => ReactNode;
}) {
  const t = useT();
  const { isOver, attach, onPaste } = useAttach(prompt, onChange, onlyText);
  const { list, field, begin, takes, onWrite } = useMentions(prompt, onChange, files);
  const anchor = `--${useId()}`;
  // Speaking takes a while, and meanwhile something else may be attached.
  const latest = useRef({ prompt, onChange });
  useLayoutEffect(() => {
    latest.current = { prompt, onChange };
  });
  const dictation = useDictation(prompt.text, (text) =>
    latest.current.onChange({ ...latest.current.prompt, text }),
  );
  const { stage, sure, unsure, canSpeak } = dictation;
  const isSpeaking = stage !== 'off';
  // What sending it was going to do when the person asked for it.
  const [wanted, setWanted] = useState<{ tail?: string }>();
  const sendIt = () => {
    if (!isSpeaking) send?.();
    else {
      setWanted({ tail });
      void dictation.stop();
    }
  };
  const speak = () => {
    onDictate?.();
    dictation.begin();
  };
  // All of it is in the box: it is sent, or the person goes on from its end.
  const onSpoken = useEffectEvent(() => {
    setWanted(undefined);
    // If it has come to mean something else meanwhile, the person says it again.
    if (wanted && wanted.tail === tail && !dictation.lack) send?.();
    else {
      field.ref.current?.focus();
      field.ref.current?.setSelectionRange(prompt.text.length, prompt.text.length);
    }
  });
  const before = useRef(stage);
  useEffect(() => {
    if (before.current !== 'off' && stage === 'off') onSpoken();
    before.current = stage;
  }, [stage]);
  // What has just been said is always in sight, however long it gets.
  const spoken = useRef<HTMLDivElement>(null);
  useLayoutEffect(() => {
    spoken.current?.scrollTo?.({ top: spoken.current.scrollHeight });
  }, [sure, unsure]);
  // While the person speaks there is no field to press them in.
  const onKey = useEffectEvent((e: KeyboardEvent) => {
    if (e.defaultPrevented || document.querySelector('dialog[open]')) return;
    // A menu, another field or another button: those keys are of whoever has the focus.
    const on = e.target instanceof Element ? e.target : document.body;
    const isOfOther = !!on.closest('[popover], input, textarea, a');
    const isOfButton = !!on.closest('button:not([data-stop])');
    const isDictate = e.ctrlKey && !e.altKey && !e.shiftKey && e.key.toLowerCase() === 'm';
    if (isDictate && canSpeak) {
      if (!e.repeat) void (isSpeaking ? dictation.stop() : speak());
    } else if (!isSpeaking || isOfOther) return;
    else if (e.key === 'Enter' && send && !e.shiftKey && !isOfButton) {
      // Held since it began, it is still that same press.
      if (!e.repeat) sendIt();
    } else if (e.key === 'Escape') dictation.leave();
    else return;
    e.preventDefault();
  });
  useEffect(() => {
    const listen = (e: KeyboardEvent) => onKey(e);
    addEventListener('keydown', listen);
    return () => removeEventListener('keydown', listen);
  }, []);
  return (
    <div className={classes(styles.box, isOver && styles.over)} style={{ anchorName: anchor }}>
      {above && <div className={styles.attached}>{above}</div>}
      <AttachedImages
        images={prompt.images}
        className={styles.attached}
        onRemove={(at) => onChange({ ...prompt, images: without(prompt.images, at) })}
      />
      <AttachedList
        attached={prompt.attached}
        className={styles.attached}
        onRemove={(at) => onChange({ ...prompt, attached: without(prompt.attached, at) })}
      />
      <MentionList {...list} anchor={anchor} />
      {isSpeaking && (
        <div ref={spoken} className={classes(styles.text, tall && styles.tall, styles.heard)}>
          {sure}
          <span className="muted">
            {unsure || (!sure && stage === 'listening' && t`I am listening…`)}
          </span>
          {!sure && stage === 'reading' && (
            <span role="status" className={classes(styles.coming, 'muted')}>
              {t`Writing down what you said…`}
            </span>
          )}
        </div>
      )}
      <textarea
        {...field}
        hidden={isSpeaking}
        className={classes(styles.text, tall && styles.tall)}
        aria-label={label}
        placeholder={isOver ? t`Drop it to attach it` : placeholder}
        value={prompt.text}
        onPaste={onPaste}
        // And not with the focus, which it also gets on its own when its page opens.
        onPointerDown={dictation.prepare}
        onChange={(e) => {
          onWrite(e);
          dictation.prepare();
          onChange({ ...prompt, text: e.target.value });
        }}
        onKeyDown={(e) => {
          if (takes(e)) return;
          if (send && e.key === 'Enter' && !e.shiftKey && !e.nativeEvent.isComposing) {
            e.preventDefault();
            send();
          }
        }}
      />
      {tail && prompt.text.trim() && <p className={styles.tail}>{tail}</p>}
      {notice && (
        <p role="status" className={styles.tail}>
          {notice}
        </p>
      )}
      {strip}
      <div className={styles.toolbar}>
        {(!instead || isSpeaking) && !onlyText && (
          <AttachMenu folder={folder} onName={files && begin} onChoose={attach} />
        )}
        {isSpeaking ? (
          <DictationBar dictation={dictation} />
        ) : (
          <>
            {instead || (
              <>
                {tools}
                <span className="grow" />
              </>
            )}
            {gauge}
            {canSpeak && <DictateButton dictation={{ ...dictation, begin: speak }} />}
          </>
        )}
        {after?.(sendIt, isSpeaking)}
      </div>
    </div>
  );
}
