/** Mirrors crates/lm-protocol (serde-renamed to camelCase at the IPC boundary). */

/** VoiceMeeter Potato layout: A1–A5 hardware outputs, B1–B3 virtual mics. */
export type BusId = "A1" | "A2" | "A3" | "A4" | "A5" | "B1" | "B2" | "B3";
export const BUS_IDS: BusId[] = ["A1", "A2", "A3", "A4", "A5", "B1", "B2", "B3"];

/** A buses feed hardware sinks; B buses are virtual sources. */
export const isHardwareBus = (id: BusId): boolean => id.startsWith("A");

export type StripKind = "virtual" | "hardware";

export interface GateParams {
  enabled: boolean;
  thresholdDb: number;
  attackMs: number;
  releaseMs: number;
  holdMs: number;
}

export interface CompParams {
  enabled: boolean;
  thresholdDb: number;
  ratio: number;
  attackMs: number;
  releaseMs: number;
  makeupDb: number;
}

/** AI noise removal (RNNoise). Hardware strips only; on/off reloads the strip. */
export interface DenoiseParams {
  enabled: boolean;
  /** 0..100 %: denoised vs. dry. */
  amount: number;
  /** 0..95 %: voice probability under which the output is silenced (0 = off). */
  voiceGate: number;
  /** How long the voice gate stays open after speech. */
  graceMs: number;
}

/** De-esser: wideband compressor keyed on a high-passed sidechain. */
export interface DeessParams {
  enabled: boolean;
  thresholdDb: number;
  freqHz: number;
  ratio: number;
}

export interface LimiterParams {
  enabled: boolean;
  thresholdDb: number;
  releaseMs: number;
}

export type EqBandKind = "low_shelf" | "peak" | "high_shelf";

export interface EqBand {
  kind: EqBandKind;
  freqHz: number;
  gainDb: number;
  q: number;
}

export interface EqParams {
  enabled: boolean;
  bands: EqBand[];
}

/** Deep-bass boost after the EQ, independent of its on/off. */
export interface BassParams {
  enabled: boolean;
  freqHz: number;
  gainDb: number;
  /** Turn the whole signal down by the boost, so no limiter has to. */
  headroom: boolean;
}

export interface StripState {
  id: number;
  kind: StripKind;
  label: string;
  /** Stable PipeWire identity (node.name) for hardware strips. */
  hwKey: string | null;
  online: boolean;
  gainDb: number;
  mute: boolean;
  solo: boolean;
  /** Input downmixed to mono, (L+R)/2 on both sides. */
  mono: boolean;
  routes: Record<BusId, boolean>;
  gate: GateParams;
  comp: CompParams;
  eq: EqParams;
  bass: BassParams;
  denoise: DenoiseParams;
  deess: DeessParams;
  /** Plugin rack (Carla) after the strip's DSP, before the routing matrix. */
  fx: boolean;
}

export interface BusState {
  id: BusId;
  label: string;
  targetHwKey: string | null;
  online: boolean;
  gainDb: number;
  mute: boolean;
  limiter: LimiterParams;
  eq: EqParams;
  bass: BassParams;
  /** Plugin rack (Carla) on the bus input, before its EQ and limiter. */
  fx: boolean;
}

export interface DeviceInfo {
  nodeName: string;
  description: string;
  mediaClass: string;
  serial: number;
  channels: number;
}

export interface AppState {
  strips: StripState[];
  buses: BusState[];
  devices: DeviceInfo[];
  profileName: string;
  /** True while linuxmeeter's System strip is the system default output. */
  takeDefaultOutput: boolean;
  /** The RNNoise plugin is installed, so hardware strips can use DENOISE. */
  denoiseAvailable: boolean;
  /** Carla, the plugin host behind FX, is installed. */
  fxAvailable: boolean;
  /** Switched-on plugin racks, keyed by rack node name (see fxNode). */
  fxStatus: Record<string, FxStatus>;
}

/** starting: Carla is loading and audio bypasses the rack for now. */
export type FxStatus = "starting" | "running" | "failed";

/** Node name of a strip's or bus's plugin rack, as lm-protocol names it. */
export const fxNode = (t: { strip: number } | { bus: BusId }): string =>
  "strip" in t ? `lm.fx.s${t.strip}` : `lm.fx.${t.bus.toLowerCase()}`;

/** One batched meter update, ~30/s. Channel layout: [peakL, peakR, rmsL, rmsR] in dBFS. */
export interface MeterFrame {
  seq: number;
  /** Keyed by strip id order in AppState.strips. */
  strips: number[][];
  /** Keyed by bus order in AppState.buses. */
  buses: number[][];
}

export type MeterKey = `s:${number}` | `b:${BusId}`;
