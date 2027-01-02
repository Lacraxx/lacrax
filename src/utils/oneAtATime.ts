// One at a time: whatever is asked meanwhile becomes a single one more.
export function oneAtATime(job: () => Promise<void>) {
  let running: Promise<void> | undefined;
  let again = false;
  // It ends when nothing is left to run, so what was asked for is already there.
  return () => {
    again = true;
    running ??= (async () => {
      try {
        while (again) {
          again = false;
          await job();
        }
      } finally {
        // In the same step the loop ends: a call in between would wait for nobody.
        running = undefined;
      }
    })();
    return running;
  };
}
