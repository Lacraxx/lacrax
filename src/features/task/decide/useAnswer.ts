import { useT } from '@verbaly/react';
import { useEffect, useLayoutEffect, useRef, useState } from 'react';
import { useApp } from '@lacrax/state/context';
import { useDraft } from '@lacrax/hooks/useDraft';
import { useSettled } from '@lacrax/hooks/useSettled';
import { type Ai, type Aside, api, type Prompt, type Task } from '@lacrax/lib/api';
import type { Review } from '@lacrax/features/task/code/useReview';
import { aiOf } from '@lacrax/utils/ais';
import { type Choice, choiceIn } from '@lacrax/utils/models';
import { AUTO, emptyPrompt, joinPrompts } from '@lacrax/utils/tasks';

// Long enough to see that the box now says something else to whoever was writing in it.
const HOLD = 700;

export type Answer = ReturnType<typeof useAnswer>;

// All the person can say to a task: what is written in its box, and what is decided in its chat.
export function useAnswer(task: Task, review: Review) {
  const app = useApp();
  const t = useT();
  const { id, status } = task;
  const request = task.decision?.id ?? '';
  const turn = `${task.since} ${request}`;
  // One box whatever happens: nobody loses what they were writing.
  const [kept, write, clear] = useDraft<Prompt>(id, {
    ...emptyPrompt(task),
    agent: task.agent,
  });
  const isHere = (ai: Ai) => app.ais.some((x) => x.id === ai);
  // The account that answered may not be in Lacrax any more: another one goes on.
  const prompt = isHere(kept.ai)
    ? kept
    : { ...kept, ...choiceIn(t, aiOf(app.ais, kept.ai), task, app.settings) };
  const { busy, settled, settle } = useSettled(turn, app.run);
  const [isSending, setSending] = useState(false);
  // Only after deciding is the next one offered: whoever only reads is not told to leave.
  const [hasDecided, setDecided] = useState(false);
  // How many times a message came back to the box: what brought it is gone from the page.
  const [hasReturned, setReturned] = useState(0);
  const written = prompt.text.trim();
  const isWorking = status === 'running' || status === 'queued';
  const goOn = t`Go on from where you left off.`;
  // What was said of some lines goes with the next message, whatever it is.
  const { unsent } = review;
  const whole = { ...prompt, comments: unsent };
  // A denial only takes words.
  const canSend = !!written || (unsent.length > 0 && status !== 'permission');

  // Sending takes a moment, and meanwhile the person goes on writing: that is not in it.
  const latest = useRef(prompt);
  const hasComments = useRef(false);
  useLayoutEffect(() => {
    latest.current = prompt;
    hasComments.current = unsent.length > 0;
  });
  // It asked for something while the person was writing: what they send is not for that yet.
  const last = useRef({ turn, at: 0 });
  useEffect(() => {
    if (last.current.turn === turn) return;
    // With nothing to send, all that is sent was written knowing what it means now.
    const hasMessage = latest.current.text.trim() || hasComments.current;
    last.current = { turn, at: hasMessage ? Date.now() : 0 };
  }, [turn]);

  const textLeft = () => {
    const { text } = latest.current;
    return text.startsWith(prompt.text) ? text.slice(prompt.text.length).trimStart() : text;
  };
  const sent = () => {
    const { images, attached } = latest.current;
    const left = {
      ...latest.current,
      text: textLeft(),
      images: images.filter((x) => !prompt.images.includes(x)),
      attached: attached.filter((x) => !prompt.attached.includes(x)),
    };
    if (left.text || left.images.length || left.attached.length) write(left);
    else clear(left);
    void review.refresh();
  };
  const decide = (action: () => Promise<unknown>, onDone?: () => void) =>
    void settle(action, () => {
      onDone?.();
      setDecided(true);
    });
  const allow = () => decide(() => api.answer(id, request, true));
  // It goes on alone, also with what is sent to it next.
  const leaveAlone = () =>
    decide(
      () => api.answer(id, request, true, '', true),
      () => write({ ...latest.current, permissions: AUTO }),
    );
  const deny = () => decide(() => api.answer(id, request, false));
  // Whoever goes on is the one that answers from then on, also in the box.
  const goOnWith = (by: Partial<Choice>, action: typeof api.resume) =>
    decide(
      () => action(id, { ...whole, ...by }, goOn),
      () => {
        latest.current = { ...latest.current, ...by };
        sent();
      },
    );
  const resume = (by: Partial<Choice> = {}) => goOnWith(by, api.resume);
  // For the plan of the one that has it, also with another one chosen in the box.
  const own =
    prompt.ai === task.ai || !isHere(task.ai)
      ? {}
      : { ai: task.ai, model: task.model, effort: task.effort };
  const wait = () => goOnWith(own, api.waitForLimit);

  const send = () => {
    if (!canSend || isSending) return;
    // At work or done, it is one more message: it means the same as when they wrote it.
    const isAnother = isWorking || status === 'idle';
    if (!isAnother && Date.now() - last.current.at < HOLD) return;
    if (isWorking) {
      setSending(true);
      void app
        .run(() => api.send(id, whole, true))
        .then((ok) => {
          setSending(false);
          if (ok) sent();
        });
    } else if (status === 'permission')
      // A denial only takes words: what was attached waits for the next message.
      decide(
        () => api.answer(id, request, false, written),
        () => write({ ...latest.current, text: textLeft() }),
      );
    else if (status === 'stopped' || status === 'limit') resume();
    else decide(() => api.send(id, whole), sent);
  };

  return {
    prompt,
    write,
    canSend,
    unsent,
    forgetUnsent: () => void review.forget(unsent),
    busy: busy || isSending,
    settled,
    hasDecided,
    hasReturned,
    isWorking,
    send,
    allow,
    leaveAlone,
    deny,
    resume,
    // With the same one, whatever is chosen in the box.
    tryAgain: () => resume(own),
    wait,
    // What is sent may still have to be read from somewhere.
    reply: (text: string | Promise<string>) =>
      decide(async () =>
        // As the box says, which may not be how its agent worked until now.
        api.send(id, { ...emptyPrompt(latest.current), agent: task.agent, text: await text }),
      ),
    stop: () => void app.run(() => api.stop(id)),
    // If it cannot, whoever asked for it says why.
    rewind: async (turn: string) => {
      const back = await api.rewind(id, turn);
      const now = latest.current;
      // Gone back, recovered and gone back again: it is still there.
      const isThere = now.text.trim() === back.text.trim();
      write(isThere ? { ...now, ...back } : joinPrompts({ ...now, ...back }, now));
      setDecided(true);
      setReturned((n) => n + 1);
      void review.refresh();
    },
    recover: ({ id: aside, messages }: Aside) =>
      decide(
        () => api.recover(id, aside),
        () => {
          // It is in the conversation again, and nobody means to send it twice.
          const now = latest.current;
          const asked = messages.find((m) => m.kind === 'user')?.text.trim();
          if (asked && now.text.trim() === asked) clear({ ...now, ...emptyPrompt(now) });
          setReturned((n) => n + 1);
          void review.refresh();
        },
      ),
    takeBack: (said: string) =>
      void app.run(async () => {
        const back = await api.takeBack(id, said);
        const now = latest.current;
        if (back) write(joinPrompts({ ...now, ...back }, now));
        void review.refresh();
      }),
  };
}
