import init, { WebDspGraph } from '../pkg/pulse_dsp_web.js';

/**
 * Universal AudioWorkletProcessor wrapping the Rust + WebAssembly WebDspGraph.
 * Performs zero-copy reads/writes directly against WASM linear memory.
 */
export class PulseWorkletProcessor extends AudioWorkletProcessor {
  constructor(options) {
    super();
    this.graph = null;
    this.wasmMemory = null;
    this.ready = false;
    this.useExternalInput = false;

    const { wasmBytes, maxBlockSize = 128 } = options.processorOptions || {};
    if (wasmBytes) {
      this._boot(wasmBytes, maxBlockSize);
    }

    this.port.onmessage = (event) => {
      const msg = event.data;
      if (!this.graph) return;

      switch (msg.type) {
        case 'OSC':
          this.graph.set_osc_params(
            msg.freqHz ?? 110.0,
            msg.detuneRatio ?? 1.005,
            msg.wf1 ?? 1,
            msg.wf2 ?? 2,
            msg.mix ?? 0.35
          );
          break;
        case 'FILTER':
          this.graph.set_filter_params(
            msg.cutoffHz ?? 1400.0,
            msg.resonance ?? 0.45,
            msg.mode ?? 0,
            msg.nonlinear ?? true
          );
          break;
        case 'DRIVE':
          this.graph.set_drive_params(
            msg.drive ?? 1.8,
            msg.asymmetry ?? 0.06,
            msg.outputGain ?? 0.8
          );
          break;
        case 'MODE':
          this.useExternalInput = Boolean(msg.useExternalInput);
          break;
      }
    };
  }

  async _boot(wasmBytes, maxBlockSize) {
    const exports = await init(wasmBytes);
    this.wasmMemory = exports.memory;
    this.graph = new WebDspGraph(sampleRate, maxBlockSize);
    this.ready = true;
    this.port.postMessage({ type: 'READY', sampleRate });
  }

  process(inputs, outputs) {
    const output = outputs[0];
    if (!output || output.length === 0) return true;

    const outL = output[0];
    const outR = output[1] || output[0];
    const frames = outL.length;

    if (!this.ready || !this.graph || !this.wasmMemory) {
      outL.fill(0);
      outR.fill(0);
      return true;
    }

    if (this.useExternalInput && inputs[0] && inputs[0].length > 0) {
      const inL = inputs[0][0];
      const inR = inputs[0][1] || inputs[0][0];
      const wasmInL = new Float32Array(this.wasmMemory.buffer, this.graph.in_left_ptr(), frames);
      const wasmInR = new Float32Array(this.wasmMemory.buffer, this.graph.in_right_ptr(), frames);
      wasmInL.set(inL);
      wasmInR.set(inR);
    }

    this.graph.process(frames, this.useExternalInput);

    const wasmOutL = new Float32Array(this.wasmMemory.buffer, this.graph.out_left_ptr(), frames);
    const wasmOutR = new Float32Array(this.wasmMemory.buffer, this.graph.out_right_ptr(), frames);

    outL.set(wasmOutL);
    outR.set(wasmOutR);

    return true;
  }
}

registerProcessor('pulse-dsp-worklet', PulseWorkletProcessor);
