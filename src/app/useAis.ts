import { useCallback, useEffect, useMemo, useState } from 'react';
import { useOneAtATime } from '@lacrax/hooks/useOneAtATime';
import { useOnFocus } from '@lacrax/hooks/useOnFocus';
import { api, type Ai, type AiAccount, type AppState, type ProgramInfo } from '@lacrax/lib/api';
import { type AiInfo, lackOf, OLD } from '@lacrax/utils/ais';
import { type Problem, toProblem } from '@lacrax/utils/problems';

// Those of this PC, always in the same order. Another one is a line here.
export function useAis(accounts?: AppState['accounts']): AiInfo[] {
  const claude = useAi('claude', accounts);
  const codex = useAi('codex', accounts);
  return useMemo(() => [claude, codex], [claude, codex]);
}

function useAi(id: Ai, accounts?: AiAccount[]): AiInfo {
  const [program, setProgram] = useState<ProgramInfo | null>(null);
  const [check, setCheck] = useState<{ running: boolean; error: Problem | null }>({
    running: false,
    error: null,
  });
  const { account = null, limits = [] } = accounts?.find((x) => x.ai === id) ?? {};
  const find = useCallback(
    () =>
      api.program(id).then(
        (found) => {
          setProgram(found);
          return !found.error;
        },
        () => false,
      ),
    [id],
  );
  useEffect(() => void find(), [find]);
  const refresh = useOneAtATime(async () => {
    setCheck((now) => ({ ...now, running: true }));
    const error = await api.refreshAccount(id).then(() => null, toProblem);
    setCheck({ running: false, error });
  });
  // On opening, with another program, and on coming back from signing in.
  useEffect(() => {
    if (program?.version) void refresh();
  }, [program, refresh]);
  const [bringing, setBringing] = useState({ running: false, isDone: false });
  const update = useOneAtATime(async () => {
    setBringing({ running: true, isDone: false });
    const error = await api.updateProgram(id).then(() => null, toProblem);
    // Without a newer one it stays as old as it was: it is not offered twice.
    setBringing({ running: false, isDone: !error });
    setCheck((now) => ({ ...now, error }));
    if (!error) await find();
  });
  // The windows where the person signs in that are still open: they can ask for another one.
  const [windows, setWindows] = useState(0);
  const signIn = useCallback(async () => {
    setWindows((n) => n + 1);
    const [hasClosed, error] = await api.signIn(id).then(
      (has) => [has, null] as const,
      (e) => [false, toProblem(e)] as const,
    );
    // Asked too early, a session that ended would pass for a good one.
    if (hasClosed) await refresh();
    if (error) setCheck((now) => ({ ...now, error }));
    setWindows((n) => n - 1);
  }, [id, refresh]);
  const signing = windows > 0;
  const [coming, setComing] = useState({ since: 0, error: null as Problem | null });
  const install = useCallback(async () => {
    setComing({ since: Date.now(), error: null });
    const [hasSession, error] = await api.installProgram(id).then(
      (has) => [has, null] as const,
      (e) => [false, toProblem(e)] as const,
    );
    // Both at once: in between, it would look as if it were ready.
    const found = await api.program(id).catch(() => null);
    if (found) setProgram(found);
    setComing({ since: 0, error: error?.reason === 'stopped_by_person' ? null : error });
    if (!error && !hasSession) void signIn();
  }, [id, signIn]);
  const stopInstalling = useCallback(() => api.stopInstalling(id), [id]);
  const isOld = !bringing.isDone && (program?.days ?? 0) >= OLD;
  const lack = lackOf({ program, account });
  useOnFocus(refresh, lack === 'session');
  // The person may have installed it by themselves meanwhile.
  useOnFocus(find, lack === 'install' && !coming.since);
  // The backend sends everything anew each time: only what changed makes another one.
  const kept = JSON.stringify([account, limits]);
  return useMemo(() => {
    const [account, limits] = JSON.parse(kept) as [AiInfo['account'], AiInfo['limits']];
    const { running: checking, error } = check;
    const updating = bringing.running;
    const now = { checking, updating, isOld, error, signing };
    const { since: installing, error: notInstalled } = coming;
    const does = { refresh, find, update, install, stopInstalling, signIn };
    return { id, program, account, limits, ...now, installing, notInstalled, ...does };
  }, [
    id,
    program,
    kept,
    check,
    bringing,
    isOld,
    coming,
    signing,
    refresh,
    find,
    update,
    install,
    stopInstalling,
    signIn,
  ]);
}
