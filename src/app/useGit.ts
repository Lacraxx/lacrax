import { useCallback, useEffect, useMemo, useState } from 'react';
import type { GitCheck } from '@lacrax/state/context';
import { useOnFocus } from '@lacrax/hooks/useOnFocus';
import { api, type GitInfo } from '@lacrax/lib/api';
import { toProblem } from '@lacrax/utils/problems';

// Nothing works without an AI. Without Git it does, and there is no way to go back.
export function useGit(): GitCheck {
  const [info, setInfo] = useState<GitInfo | null>(null);
  const [coming, setComing] = useState({ since: 0, error: null as GitCheck['error'] });
  const find = useCallback(() => api.git().then(setInfo, () => {}), []);
  useEffect(() => void find(), [find]);
  const isMissing = !!info && !info.version;
  // The person may have installed it by themselves meanwhile.
  useOnFocus(find, isMissing && !coming.since);
  const install = useCallback(async () => {
    setComing({ since: Date.now(), error: null });
    const error = await api.installGit().then(() => null, toProblem);
    await find();
    setComing({ since: 0, error: error?.reason === 'stopped_by_person' ? null : error });
  }, [find]);
  return useMemo(() => {
    const { since: installing, error } = coming;
    const stop = () => void api.stopInstallingGit().catch(() => {});
    return { isMissing, installs: info?.installs ?? null, installing, error, install, stop };
  }, [isMissing, info, coming, install]);
}
