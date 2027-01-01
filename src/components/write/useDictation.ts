import { useEffect, useRef, useState } from 'react';
import { useApp } from '@lacrax/state/context';
import { useBackendEvent } from '@lacrax/hooks/useBackendEvent';
import { api, type Heard, type VoiceInfo } from '@lacrax/lib/api';
import { currentLocale } from '@lacrax/lib/i18n';
import {
  loudness,
  type Microphone,
  type NoMicrophone,
  openMicrophone,
  whyNone,
} from '@lacrax/lib/microphone';
import { hereOf } from '@lacrax/utils/agents';
import { type Problem, toProblem } from '@lacrax/utils/problems';

// "reading" is for the last words, once the person stops.
export type Dictating = 'off' | 'listening' | 'reading';
// Why the person cannot speak.
export type NoVoice = NoMicrophone | Problem;

const NOTHING: Heard = { sure: '', unsure: '' };
// Nobody is silent this long after pressing it to speak.
const SILENCE = 4000;
const QUIET = 0.03;
// While they write it stays open, and it is not asked for with each letter.
const AGAIN = 60_000;

// After what was already written, without sticking to it.
const joined = (before: string, said: string) =>
  before && said && !/\s$/.test(before) ? `${before} ${said}` : before + said;

// What the person says, in the box where they would write it. Nothing is ever sent by itself.
export function useDictation(text: string, write: (text: string) => void) {
  const app = useApp();
  const { voice } = app;
  const [stage, setStage] = useState<Dictating>('off');
  const [heard, setHeard] = useState(NOTHING);
  const [lack, setLack] = useState<NoVoice>();
  const [isSilent, setSilent] = useState(false);
  // Before speaking: Escape leaves it like that.
  const [before, setBefore] = useState('');
  // How loud it has been, for who draws it.
  const loud = useRef<number[]>([]);
  // One at a time. What arrives late of another one is of nobody.
  const now = useRef({
    turn: 0,
    // From the moment it is pressed until its last word is written, or it is left.
    isOn: false,
    microphone: undefined as Microphone | undefined,
  });
  const sent = useRef<Promise<unknown>>(Promise.resolve());
  const asked = useRef(0);

  const close = async () => {
    now.current.turn++;
    const { microphone } = now.current;
    now.current.microphone = undefined;
    await microphone?.close();
  };
  const drop = () => {
    now.current.isOn = false;
    void close();
    void api.forgetListening().catch(() => {});
    setStage('off');
  };
  const fail = (why: unknown) => {
    drop();
    setLack(whyNone(why) ?? toProblem(why));
  };

  // Also with the voice still on its way: what is said meanwhile is kept, and written later.
  const begin = async () => {
    setLack(undefined);
    setHeard(NOTHING);
    setBefore(text);
    setStage('listening');
    setSilent(false);
    loud.current = [];
    const turn = ++now.current.turn;
    now.current.isOn = true;
    const isMine = () => now.current.turn === turn;
    // How the names of what they work with are written.
    const names = [...app.projects, ...hereOf(app.agents)].map((x) => x.name);
    sent.current = api.listen(currentLocale(), names).catch((e) => {
      if (isMine()) fail(e);
    });
    try {
      const microphone = await openMicrophone(app.settings.microphone, (samples) => {
        if (!isMine()) return;
        loud.current.push(loudness(samples));
        // One after another, also those from before the one that hears was ready.
        sent.current = sent.current.then(() => api.hear(samples)).catch(() => {});
      });
      if (isMine()) now.current.microphone = microphone;
      else await microphone.close();
    } catch (e) {
      if (isMine()) fail(e);
    }
  };

  // It takes a second to open: it does when the person goes to write, and may speak instead.
  const prepare = () => {
    if (voice?.stage !== 'ready' || Date.now() - asked.current < AGAIN) return;
    asked.current = Date.now();
    void api.prepareVoice().catch(() => {});
  };

  // Back to how it was before speaking.
  const leave = () => {
    drop();
    write(before);
  };

  const stop = async () => {
    if (stage !== 'listening') return;
    setStage('reading');
    const closed = close();
    const { turn } = now.current;
    const isMine = () => now.current.turn === turn;
    await closed;
    await sent.current;
    // The person may leave it meanwhile, and then nobody waits for it.
    if (!isMine()) return;
    try {
      const said = await api.stopListening();
      if (isMine()) write(joined(before, said));
    } catch (e) {
      // What was heard so far is already in the box.
      if (isMine()) setLack(toProblem(e));
    }
    if (!isMine()) return;
    now.current.isOn = false;
    setStage('off');
  };

  useBackendEvent<Heard>('heard', (said) => {
    // One that is late, after the last words were written, would take their place.
    if (!now.current.isOn) return;
    setHeard(said);
    setSilent(false);
    write(joined(before, said.sure + said.unsure));
  });

  // It could not come, or it fell.
  useBackendEvent<VoiceInfo>('voice', (info) => {
    if (info.error && stage === 'listening') fail(info.error);
  });

  // With no window there is no wave, and nobody would know that it goes on.
  useBackendEvent('hidden', () => stop());

  const isListening = stage === 'listening';
  useEffect(() => {
    if (!isListening) return;
    const i = setTimeout(() => setSilent(!loud.current.some((x) => x > QUIET)), SILENCE);
    return () => clearTimeout(i);
  }, [isListening]);

  // The box is gone, with somebody speaking to it, or with their last words still to come.
  useEffect(() => {
    const own = now.current;
    return () => {
      if (!own.isOn) return;
      own.turn++;
      void own.microphone?.close();
      void api.forgetListening().catch(() => {});
    };
  }, []);

  return {
    stage,
    isSilent,
    lack,
    loud,
    // What was written before, with what is heard, and what of that can still change.
    sure: stage === 'listening' ? joined(before, heard.sure) : text,
    unsure: stage === 'listening' ? heard.unsure : '',
    canSpeak: !!voice && voice.stage !== 'none',
    prepare,
    begin: (): void => void begin(),
    leave,
    stop,
  };
}
