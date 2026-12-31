import capture from './capture.js?url&no-inline';

// How the one that writes down what is said takes it.
const RATE = 16_000;

export interface Microphone {
  close: () => Promise<void>;
}

// Why there is none: this PC has no microphone, or Windows does not let Lacrax use it.
export type NoMicrophone = 'none' | 'blocked';
export const whyNone = (e: unknown): NoMicrophone | undefined => {
  const name = e instanceof DOMException ? e.name : '';
  if (name === 'NotFoundError' || name === 'OverconstrainedError') return 'none';
  return name === 'NotAllowedError' || name === 'NotReadableError' ? 'blocked' : undefined;
};

// `id`: the one that the person chose. If it is not plugged in any more, the one of the system.
export async function openMicrophone(
  id: string,
  onSound: (samples: Float32Array) => void,
): Promise<Microphone> {
  const stream = await navigator.mediaDevices.getUserMedia({
    audio: {
      ...(id && { deviceId: { ideal: id } }),
      echoCancellation: true,
      noiseSuppression: true,
      autoGainControl: true,
    },
  });
  const end = () => stream.getTracks().forEach((track) => track.stop());
  const sound = new AudioContext({ sampleRate: RATE });
  try {
    await sound.audioWorklet.addModule(capture);
    const ear = new AudioWorkletNode(sound, 'capture', { numberOfOutputs: 0 });
    ear.port.onmessage = ({ data }: MessageEvent<Float32Array>) => onSound(data);
    sound.createMediaStreamSource(stream).connect(ear);
  } catch (e) {
    end();
    await sound.close();
    throw e;
  }
  return {
    close: async () => {
      end();
      await sound.close();
    },
  };
}

// They have no names until the person has used one.
export const microphones = async () =>
  (await navigator.mediaDevices.enumerateDevices())
    .filter((x) => x.kind === 'audioinput' && x.deviceId !== 'communications' && x.label)
    .map(({ deviceId, label }) => ({ id: deviceId === 'default' ? '' : deviceId, name: label }));

// How loud it is, from 0 to 1.
export const loudness = (samples: Float32Array) =>
  Math.min(1, Math.sqrt(samples.reduce((sum, x) => sum + x * x, 0) / samples.length) * 6);
