// Microphone capture for speech to text (lib/speech.ts). Runs on the audio thread: posts each
// block of mono samples (channels averaged) to the page. Served from 'self' so the Tauri CSP
// allows it; nothing leaves the machine.
class BmMic extends AudioWorkletProcessor {
  process(inputs) {
    const chans = inputs[0];
    if (chans && chans.length) {
      const n = chans[0].length;
      const out = new Float32Array(n);
      for (const c of chans) for (let i = 0; i < n; i++) out[i] += c[i] / chans.length;
      this.port.postMessage(out, [out.buffer]);
    }
    return true;
  }
}
registerProcessor("bm-mic", BmMic);
