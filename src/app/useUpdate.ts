import { useCallback, useEffect, useEffectEvent, useMemo, useState } from 'react';
import { flushSync } from 'react-dom';
import type { Update } from '@lacrax/state/context';
import { api } from '@lacrax/lib/api';
import { toProblem } from '@lacrax/utils/problems';

const EVERY = 6 * 60 * 60 * 1000;
// What the frame of the logo takes to be drawn: `cover-draw` in cover.css
const DRAWS_IN = 900;

// Looks for a newer Lacrax every so often, brings it, and restarts with it when the person says.
export function useUpdate(isOn: boolean, openTask = ''): Update {
  const [version, setVersion] = useState('');
  const [stage, setStage] = useState<Update['stage'] | 'bringing'>('none');

  const bring = useCallback(async () => {
    try {
      await api.downloadUpdate();
      setStage('ready');
    } catch (e) {
      setStage(toProblem(e));
    }
  }, []);
  const onFound = useEffectEvent((found: string | null) => {
    if (!found) return;
    // An even newer one: what was ready no longer is.
    if (found !== version || stage !== 'ready') setStage('bringing');
    setVersion(found);
    void bring();
  });
  useEffect(() => {
    if (!isOn) return;
    // Being offline is not something to complain about: it asks again later.
    const look = () => void api.checkUpdate().then(onFound, () => undefined);
    look();
    const i = setInterval(look, EVERY);
    return () => clearInterval(i);
  }, [isOn]);

  const retry = useCallback(() => {
    setStage('retrying');
    void bring();
  }, [bring]);
  const restart = useCallback(
    async (onFailed: () => void) => {
      setStage('restarting');
      await new Promise((done) => setTimeout(done, DRAWS_IN));
      try {
        await api.installUpdate(openTask);
      } catch (e) {
        // At once: the button is back where the cover was, and its panel can be opened.
        flushSync(() => setStage(toProblem(e)));
        onFailed();
      }
    },
    [openTask],
  );
  // While it comes there is nothing to do about it, so nothing is said.
  const told = isOn && stage !== 'bringing' ? stage : 'none';
  return useMemo(() => ({ version, stage: told, retry, restart }), [version, told, retry, restart]);
}
