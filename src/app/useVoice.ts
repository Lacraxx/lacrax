import { useEffect, useState } from 'react';
import { useBackendEvent } from '@lacrax/hooks/useBackendEvent';
import { api, type VoiceInfo } from '@lacrax/lib/api';

// Whether the person can speak instead of writing, and how much of what that takes is here.
export function useVoice() {
  const [info, setInfo] = useState<VoiceInfo | null>(null);
  useEffect(() => void api.voiceInfo().then(setInfo, () => {}), []);
  useBackendEvent<VoiceInfo>('voice', setInfo);
  return info;
}
