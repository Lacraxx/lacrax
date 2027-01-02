import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { useOneAtATime } from '@lacrax/hooks/useOneAtATime';
import { useOnFocus } from '@lacrax/hooks/useOnFocus';
import {
  type Ai,
  type AiAccount,
  type AiKind,
  api,
  type AppState,
  type ProgramInfo,
} from '@lacrax/lib/api';
import { type AiInfo, kindOf, lackOf, OLD } from '@lacrax/utils/ais';
import { oneAtATime } from '@lacrax/utils/oneAtATime';
import { type Problem, toProblem } from '@lacrax/utils/problems';

// Those of this PC, always in the same order. Another AI is a line more in the first three.
export function useAis(accounts?: AppState['accounts']) {
  const asked = useAsked();
  const claude = useProgram('claude', asked);
  const codex = useProgram('codex', asked);
  // The backend sends everything anew each time: only what changed makes another one.
  const kept = JSON.stringify(accounts ?? []);
  const ais = useMemo(() => {
    const all = JSON.parse(kept) as AiAccount[];
    return [claude, codex].flatMap(({ kind, ...program }) => {
      const own = all.filter((x) => kindOf(x.ai) === kind);
      // Until the history is read, and the first time ever, nobody has said whose it is.
      const known = own.length ? own : [{ ai: kind, name: '', account: null, limits: [] }];
      return known.map(({ ai: id, name, account, limits }): AiInfo => {
        const { checking, error, windows } = asked.of[id] ?? QUIET;
        const now = { checking, error, signing: windows > 0 };
        return { id, name, account, limits, ...program, ...now, ...asked.doing(id) };
      });
    });
  }, [claude, codex, kept, asked]);
  // On opening, with another program, with another account, and on coming back from signing in.
  const seen = useRef(new Map<Ai, ProgramInfo>());
  useEffect(() => {
    for (const { id, program, refresh } of ais) {
      if (!program?.version || seen.current.get(id) === program) continue;
      seen.current.set(id, program);
      void refresh();
    }
  }, [ais]);
  const signedOut = ais.filter((ai) => lackOf(ai) === 'session');
  useOnFocus(() => signedOut.forEach((ai) => void ai.refresh()), signedOut.length > 0);
  const { doing } = asked;
  const addAccount = useCallback(
    async (kind: AiKind) => {
      const id = await api.addAccount(kind);
      void doing(id).signIn();
      return id;
    },
    [doing],
  );
  return { ais, addAccount };
}

interface Asked {
  checking: boolean;
  error: Problem | null;
  // Those where the person signs in that are still open: they can ask for another one.
  windows: number;
}
const QUIET: Asked = { checking: false, error: null, windows: 0 };
type Doing = Pick<AiInfo, 'refresh' | 'signIn'>;

// What is asked of each account, however many there are, and how that goes.
function useAsked() {
  const [of, setOf] = useState<Partial<Record<Ai, Asked>>>({});
  const change = useCallback(
    (id: Ai, next: (now: Asked) => Partial<Asked>) =>
      setOf((all) => {
        const now = all[id] ?? QUIET;
        return { ...all, [id]: { ...now, ...next(now) } };
      }),
    [],
  );
  const all = useRef(new Map<Ai, Doing>());
  const doing = useCallback(
    (id: Ai) => {
      const known = all.current.get(id);
      if (known) return known;
      const refresh = oneAtATime(async () => {
        change(id, () => ({ checking: true }));
        const error = await api.refreshAccount(id).then(() => null, toProblem);
        change(id, () => ({ checking: false, error }));
      });
      const signIn = async () => {
        change(id, ({ windows }) => ({ windows: windows + 1 }));
        const [hasClosed, error] = await api.signIn(id).then(
          (has) => [has, null] as const,
          (e) => [false, toProblem(e)] as const,
        );
        // Asked too early, a session that ended would pass for a good one.
        if (hasClosed) await refresh();
        change(id, (now) => ({ windows: now.windows - 1, error: error ?? now.error }));
      };
      const own = { refresh, signIn };
      all.current.set(id, own);
      return own;
    },
    [change],
  );
  return useMemo(() => ({ of, change, doing }), [of, change, doing]);
}

// The program of an AI, the same one for all of its accounts.
function useProgram(kind: AiKind, { change, doing }: ReturnType<typeof useAsked>) {
  const [program, setProgram] = useState<ProgramInfo | null>(null);
  const find = useCallback(
    () =>
      api.program(kind).then(
        (found) => {
          setProgram(found);
          return !found.error;
        },
        () => false,
      ),
    [kind],
  );
  useEffect(() => void find(), [find]);
  const [bringing, setBringing] = useState({ running: false, isDone: false });
  const update = useOneAtATime(async () => {
    setBringing({ running: true, isDone: false });
    const error = await api.updateProgram(kind).then(() => null, toProblem);
    // Without a newer one it stays as old as it was: it is not offered twice.
    setBringing({ running: false, isDone: !error });
    change(kind, () => ({ error }));
    if (!error) await find();
  });
  const [coming, setComing] = useState({ since: 0, error: null as Problem | null });
  const install = useCallback(async () => {
    setComing({ since: Date.now(), error: null });
    const [hasSession, error] = await api.installProgram(kind).then(
      (has) => [has, null] as const,
      (e) => [false, toProblem(e)] as const,
    );
    // Both at once: in between, it would look as if it were ready.
    const found = await api.program(kind).catch(() => null);
    if (found) setProgram(found);
    setComing({ since: 0, error: error?.reason === 'stopped_by_person' ? null : error });
    if (!error && !hasSession) void doing(kind).signIn();
  }, [kind, doing]);
  const stopInstalling = useCallback(() => api.stopInstalling(kind), [kind]);
  const isOld = !bringing.isDone && (program?.days ?? 0) >= OLD;
  // The person may have installed it by themselves meanwhile.
  useOnFocus(find, lackOf({ program, account: null }) === 'install' && !coming.since);
  return useMemo(() => {
    const does = { find, update, install, stopInstalling };
    const { since: installing, error: notInstalled } = coming;
    return { kind, program, updating: bringing.running, isOld, installing, notInstalled, ...does };
  }, [kind, program, bringing, isOld, coming, find, update, install, stopInstalling]);
}
