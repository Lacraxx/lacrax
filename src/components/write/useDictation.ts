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

// "waiting" is for the voice, which is still on its way, and "reading", for its last words.
export type Dictating = 'off' | 'waiting' | 'listening' | 'reading';
// Why the person cannot speak.
export type NoVoice = NoMicrophone | Problem;

const NOTHING: Heard = { sure: '', unsure: '' };
// Nobody is silent this long after pressing it to speak.
const SILENCE = 4000;
const QUIET = 0.03;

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
    // Also while it opens, which can take longer than the person stays on the page.
    isOpen: false,
    microphone: undefined as Microphone | undefined,
  });
  const sent = useRef<Promise<unknown>>(Promise.resolve());

  const close = async () => {
    now.current.turn++;
    now.current.isOpen = false;
    const { microphone } = now.current;
    now.current.microphone = undefined;
    await microphone?.close();
  };
  const fail = (why: unknown) => {
    void close();
    void api.forgetListening().catch(() => {});
    setStage('off');
    setLack(whyNone(why) ?? toProblem(why));
  };

  const begin = async (info = voice) => {
    setLack(undefined);
    setHeard(NOTHING);
    setBefore(text);
    if (info?.stage !== 'ready') {
      setStage('waiting');
      // On its way it is only a matter of time. Missing, it is asked for again.
      if (info?.stage === 'missing') await api.bringVoice().catch(fail);
      return;
    }
    setStage('listening');
    setSilent(false);
    loud.current = [];
    const turn = ++now.current.turn;
    now.current.isOpen = true;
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

  // Back to how it was before speaking.
  const leave = () => {
    if (stage === 'listening') {
      void close();
      void api.forgetListening().catch(() => {});
      write(before);
    }
    setStage('off');
  };

  const stop = async () => {
    if (stage === 'waiting') return leave();
    if (stage !== 'listening') return;
    setStage('reading');
    await close();
    await sent.current;
    const { turn } = now.current;
    try {
      const said = await api.stopListening();
      if (now.current.turn === turn) write(joined(before, said));
    } catch (e) {
      // What was heard so far is already in the box.
      setLack(toProblem(e));
    }
    if (now.current.turn === turn) setStage('off');
  };

  useBackendEvent<Heard>('heard', (said) => {
    if (stage !== 'listening') return;
    setHeard(said);
    setSilent(false);
    write(joined(before, said.sure + said.unsure));
  });

  // It has just come, and the person already pressed it. Or it could not, or it fell.
  useBackendEvent<VoiceInfo>('voice', (info) => {
    if (stage === 'waiting' && info.stage === 'ready') void begin(info);
    else if (info.error && (stage === 'waiting' || stage === 'listening')) fail(info.error);
  });

  // With no window there is no wave, and nobody would know that it goes on.
  useBackendEvent('hidden', () => stop());

  const isListening = stage === 'listening';
  useEffect(() => {
    if (!isListening) return;
    const i = setTimeout(() => setSilent(!loud.current.some((x) => x > QUIET)), SILENCE);
    return () => clearTimeout(i);
  }, [isListening]);

  // The box is gone, with somebody speaking to it.
  useEffect(() => {
    const own = now.current;
    return () => {
      if (!own.isOpen) return;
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
    share: voice?.share ?? 0,
    prepare: () => void (voice?.stage === 'ready' && api.prepareVoice().catch(() => {})),
    begin: (): void => void begin(),
    leave,
    stop,
  };
}
