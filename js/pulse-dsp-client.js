/**
 * High-level Web Audio API wrapper for initializing and controlling the Rust WASM DSP engine.
 */
export class PulseDspNode {
  constructor(audioContext, workletNode) {
    this.context = audioContext;
    this.node = workletNode;
  }

  static async create(audioContext, wasmUrl, workletUrl, maxBlockSize = 128) {
    const response = await fetch(wasmUrl);
    const wasmBytes = await response.arrayBuffer();

    await audioContext.audioWorklet.addModule(workletUrl);

    const workletNode = new AudioWorkletNode(audioContext, 'pulse-dsp-worklet', {
      numberOfInputs: 1,
      numberOfOutputs: 1,
      outputChannelCount: [2],
      processorOptions: { wasmBytes, maxBlockSize },
    });

    await new Promise((resolve) => {
      workletNode.port.onmessage = (e) => {
        if (e.data?.type === 'READY') resolve(e.data);
      };
    });

    return new PulseDspNode(audioContext, workletNode);
  }

  connect(destination) {
    return this.node.connect(destination);
  }

  disconnect() {
    this.node.disconnect();
  }

  setOscillator({ freqHz, detuneRatio, wf1, wf2, mix }) {
    this.node.port.postMessage({ type: 'OSC', freqHz, detuneRatio, wf1, wf2, mix });
  }

  setFilter({ cutoffHz, resonance, mode, nonlinear }) {
    this.node.port.postMessage({ type: 'FILTER', cutoffHz, resonance, mode, nonlinear });
  }

  setDrive({ drive, asymmetry, outputGain }) {
    this.node.port.postMessage({ type: 'DRIVE', drive, asymmetry, outputGain });
  }

  setExternalInputMode(useExternalInput) {
    this.node.port.postMessage({ type: 'MODE', useExternalInput });
  }
}
