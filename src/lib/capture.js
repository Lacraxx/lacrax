// Runs apart from the window, in the thread of the sound: it hands it over in pieces of 80 ms.
const SAMPLES = 1280;

class Capture extends globalThis.AudioWorkletProcessor {
  constructor() {
    super();
    this.piece = new Float32Array(SAMPLES);
    this.at = 0;
  }
  process([input]) {
    const [sound] = input;
    for (const sample of sound ?? []) {
      this.piece[this.at++] = sample;
      if (this.at < SAMPLES) continue;
      this.port.postMessage(this.piece, [this.piece.buffer]);
      this.piece = new Float32Array(SAMPLES);
      this.at = 0;
    }
    return true;
  }
}
globalThis.registerProcessor('capture', Capture);
