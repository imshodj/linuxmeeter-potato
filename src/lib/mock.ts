/** Fake backend: realistic AppState + synthesized 30 fps meter stream.
 *
 * The simulation honors live mixer state (gain, mute, solo, routing), so bus
 * meters actually respond when you pull a fader or punch a route button —
 * design iteration feels like the real app.
 */
import { BUS_IDS, fxNode, type AppState, type BusId, type BusState, type MeterFrame, type StripState } from "./types";
import type { Ipc, Target, UiPrefs } from "./ipc";
import { powerSum } from "./utils/db";

type SimKind = "speech" | "music" | "steady";

interface Sim {
  kind: SimKind;
  base: number;
  spread: number;
  phase: number;
  noise: number;
  out: number;
}

function makeSim(kind: SimKind, base: number, spread: number, phase: number): Sim {
  return { kind, base, spread, phase, noise: 0, out: -90 };
}

function simLevel(s: Sim, t: number, dt: number): number {
  s.noise = Math.max(-3, Math.min(3, (s.noise + (Math.random() - 0.5) * dt * 40) * 0.985));
  let db: number;
  if (s.kind === "speech") {
    const active = Math.sin(t * 0.55 + s.phase) + Math.sin(t * 1.7 + s.phase * 2) * 0.5 > -0.1;
    db = active ? s.base + Math.sin(t * 6 + s.phase) * s.spread * 0.4 + s.noise * 2 : -90;
  } else if (s.kind === "music") {
    const beat = Math.pow(Math.max(0, Math.sin(t * Math.PI * 2 * 1.9 + s.phase)), 10) * 7;
    db = s.base + beat + Math.sin(t * 0.23 + s.phase) * s.spread * 0.5 + s.noise;
  } else {
    db = s.base + Math.sin(t * 0.4 + s.phase) * s.spread * 0.5 + s.noise;
  }
  s.out += (db - s.out) * Math.min(1, dt * (db > s.out ? 30 : 9));
  return s.out;
}

const defaultEq = () => ({
  enabled: false,
  bands: [
    { kind: "low_shelf" as const, freqHz: 100, gainDb: 0, q: 0.7 },
    { kind: "peak" as const, freqHz: 400, gainDb: 0, q: 1 },
    { kind: "peak" as const, freqHz: 2500, gainDb: 0, q: 1 },
    { kind: "high_shelf" as const, freqHz: 8000, gainDb: 0, q: 0.7 },
    { kind: "low_shelf" as const, freqHz: 300, gainDb: 0, q: 0.7 },
    { kind: "peak" as const, freqHz: 400, gainDb: 0, q: 0.8 },
    { kind: "peak" as const, freqHz: 3000, gainDb: 0, q: 0.8 },
    { kind: "high_shelf" as const, freqHz: 3500, gainDb: 0, q: 0.7 },
  ],
});
const defaultBass = () => ({ enabled: false, freqHz: 36, gainDb: 6, headroom: true });
const defaultGate = () => ({ enabled: false, thresholdDb: -40, attackMs: 20, releaseMs: 100, holdMs: 50 });
const defaultComp = () => ({ enabled: false, thresholdDb: -18, ratio: 4, attackMs: 20, releaseMs: 100, makeupDb: 0 });
const defaultDenoise = () => ({ enabled: false, amount: 100, voiceGate: 0, graceMs: 200 });
const defaultDeess = () => ({ enabled: false, thresholdDb: -30, freqHz: 6000, ratio: 6 });
const defaultLimiter = () => ({ enabled: true, thresholdDb: -1, releaseMs: 50 });

const routes = (on: BusId[]): Record<BusId, boolean> =>
  Object.fromEntries(BUS_IDS.map((b) => [b, on.includes(b)])) as Record<BusId, boolean>;

const state: AppState = {
  profileName: "Default",
  takeDefaultOutput: false,
  denoiseAvailable: true,
  fxAvailable: true,
  fxStatus: {},
  strips: [
    { id: 1, kind: "hardware", label: "Mic", hwKey: "alsa_input.usb-ZOOM_Corporation_UAC-2", online: true, gainDb: -4, mute: false, solo: false, mono: false, routes: routes(["A2", "B1"]), gate: defaultGate(), comp: defaultComp(), eq: defaultEq(), bass: defaultBass(), denoise: defaultDenoise(), deess: defaultDeess(), fx: false },
    { id: 2, kind: "hardware", label: "Line In", hwKey: "alsa_input.pci-0000_31_00.4.analog-stereo", online: true, gainDb: -12, mute: false, solo: false, mono: false, routes: routes(["A1"]), gate: defaultGate(), comp: defaultComp(), eq: defaultEq(), bass: defaultBass(), denoise: defaultDenoise(), deess: defaultDeess(), fx: false },
    { id: 3, kind: "hardware", label: "Webcam", hwKey: "alsa_input.usb-046d_HD_Pro_Webcam_C920", online: true, gainDb: -8, mute: true, solo: false, mono: false, routes: routes(["B2"]), gate: defaultGate(), comp: defaultComp(), eq: defaultEq(), bass: defaultBass(), denoise: defaultDenoise(), deess: defaultDeess(), fx: false },
    { id: 4, kind: "hardware", label: "Input 4", hwKey: null, online: false, gainDb: 0, mute: false, solo: false, mono: false, routes: routes([]), gate: defaultGate(), comp: defaultComp(), eq: defaultEq(), bass: defaultBass(), denoise: defaultDenoise(), deess: defaultDeess(), fx: false },
    { id: 5, kind: "hardware", label: "Input 5", hwKey: null, online: false, gainDb: 0, mute: false, solo: false, mono: false, routes: routes([]), gate: defaultGate(), comp: defaultComp(), eq: defaultEq(), bass: defaultBass(), denoise: defaultDenoise(), deess: defaultDeess(), fx: false },
    { id: 6, kind: "virtual", label: "System", hwKey: null, online: true, gainDb: 0, mute: false, solo: false, mono: false, routes: routes(["A1", "A2"]), gate: defaultGate(), comp: defaultComp(), eq: defaultEq(), bass: defaultBass(), denoise: defaultDenoise(), deess: defaultDeess(), fx: false },
    { id: 7, kind: "virtual", label: "Music", hwKey: null, online: true, gainDb: -3.2, mute: false, solo: false, mono: false, routes: routes(["A1", "A2", "B1"]), gate: defaultGate(), comp: defaultComp(), eq: defaultEq(), bass: defaultBass(), denoise: defaultDenoise(), deess: defaultDeess(), fx: false },
    { id: 8, kind: "virtual", label: "Chat", hwKey: null, online: true, gainDb: -6, mute: false, solo: false, mono: false, routes: routes(["A2", "B1"]), gate: defaultGate(), comp: defaultComp(), eq: defaultEq(), bass: defaultBass(), denoise: defaultDenoise(), deess: defaultDeess(), fx: false },
  ],
  buses: [
    { id: "A1", label: "Speakers", targetHwKey: "alsa_output.pci-0000_2f_00.1.hdmi-stereo", online: true, gainDb: 0, mute: false, limiter: defaultLimiter(), eq: defaultEq(), bass: defaultBass(), fx: false },
    { id: "A2", label: "Headphones", targetHwKey: "alsa_output.usb-ZOOM_Corporation_UAC-2", online: true, gainDb: -2.5, mute: false, limiter: defaultLimiter(), eq: defaultEq(), bass: defaultBass(), fx: false },
    { id: "A3", label: "A3", targetHwKey: null, online: false, gainDb: 0, mute: false, limiter: defaultLimiter(), eq: defaultEq(), bass: defaultBass(), fx: false },
    { id: "A4", label: "A4", targetHwKey: null, online: false, gainDb: 0, mute: false, limiter: defaultLimiter(), eq: defaultEq(), bass: defaultBass(), fx: false },
    { id: "A5", label: "A5", targetHwKey: null, online: false, gainDb: 0, mute: false, limiter: defaultLimiter(), eq: defaultEq(), bass: defaultBass(), fx: false },
    { id: "B1", label: "Stream Mic", targetHwKey: null, online: true, gainDb: 0, mute: false, limiter: defaultLimiter(), eq: defaultEq(), bass: defaultBass(), fx: false },
    { id: "B2", label: "Aux", targetHwKey: null, online: true, gainDb: -6, mute: false, limiter: defaultLimiter(), eq: defaultEq(), bass: defaultBass(), fx: false },
    { id: "B3", label: "VAIO 3", targetHwKey: null, online: true, gainDb: 0, mute: false, limiter: defaultLimiter(), eq: defaultEq(), bass: defaultBass(), fx: false },
  ],
  devices: [
    { nodeName: "alsa_input.usb-ZOOM_Corporation_UAC-2", description: "ZOOM UAC-2", mediaClass: "Audio/Source", serial: 67, channels: 2 },
    { nodeName: "alsa_input.pci-0000_31_00.4.analog-stereo", description: "Onboard Analog", mediaClass: "Audio/Source", serial: 63, channels: 2 },
    { nodeName: "alsa_input.usb-046d_HD_Pro_Webcam_C920", description: "C920 Webcam Mic", mediaClass: "Audio/Source", serial: 45, channels: 2 },
    { nodeName: "alsa_output.pci-0000_2f_00.1.hdmi-stereo", description: "HDMI / DisplayPort", mediaClass: "Audio/Sink", serial: 65, channels: 2 },
    { nodeName: "alsa_output.usb-ZOOM_Corporation_UAC-2", description: "ZOOM UAC-2", mediaClass: "Audio/Sink", serial: 66, channels: 2 },
  ],
};

const sims = new Map<number, Sim>([
  [1, makeSim("speech", -24, 9, 1.7)],
  [2, makeSim("steady", -36, 3, 4.1)],
  [3, makeSim("speech", -28, 9, 2.9)],
  [4, makeSim("steady", -40, 3, 1.1)],
  [5, makeSim("steady", -40, 3, 5.2)],
  [6, makeSim("steady", -30, 6, 2.3)],
  [7, makeSim("music", -11, 4, 0.4)],
  [8, makeSim("speech", -22, 8, 3.6)],
]);

function findStrip(id: number): StripState | undefined {
  return state.strips.find((s) => s.id === id);
}

let mockAutostart = false;

const UNDO = "Before last restore";
const backups = new Map<string, { savedMs: number; ui: UiPrefs; state: AppState }>();

const meterSubs = new Set<(f: MeterFrame) => void>();
const stateSubs = new Set<(s: AppState) => void>();
let seq = 0;
let timer: ReturnType<typeof setInterval> | undefined;
let lastTick = 0;

function startSim(): void {
  if (timer) return;
  lastTick = performance.now();
  timer = setInterval(() => {
    const now = performance.now();
    const t = now / 1000;
    const dt = Math.min(0.1, (now - lastTick) / 1000);
    lastTick = now;

    const anySolo = state.strips.some((s) => s.solo);
    const levels = new Map<number, number>();
    const stripFrames: number[][] = state.strips.map((s) => {
      const raw = simLevel(sims.get(s.id)!, t, dt);
      const audible = !s.mute && (!anySolo || s.solo) && s.online;
      const lvl = audible && s.gainDb !== -Infinity ? raw + s.gainDb : -90;
      levels.set(s.id, lvl);
      const jitter = () => Math.random() * 1.2;
      return [lvl + 0.6 + jitter(), lvl - 0.6 + jitter(), lvl - 2.5, lvl - 2.8];
    });
    const busFrames: number[][] = state.buses.map((b) => {
      const inputs = state.strips.filter((s) => s.routes[b.id]).map((s) => levels.get(s.id)!);
      const sum = b.mute ? -90 : powerSum(inputs) + b.gainDb;
      return [sum + 0.4, sum - 0.4, sum - 2.5, sum - 2.7];
    });

    const frame: MeterFrame = { seq: seq++, strips: stripFrames, buses: busFrames };
    for (const cb of meterSubs) cb(frame);
  }, 33);
}

function target(t: Target): StripState | BusState | undefined {
  return "strip" in t ? findStrip(t.strip) : state.buses.find((b) => b.id === t.bus);
}

/** A rack "loads" for a moment, like Carla does, then runs. */
function mockFx(t: Target, on: boolean): void {
  const o = target(t);
  if (!o) return;
  const node = fxNode(t);
  o.fx = on;
  if (!on) {
    delete state.fxStatus[node];
  } else if (!state.fxStatus[node]) {
    state.fxStatus[node] = "starting";
    setTimeout(() => {
      if (state.fxStatus[node] === "starting") state.fxStatus[node] = "running";
      emitState();
    }, 1500);
  }
  emitState();
}

function emitState(): void {
  for (const cb of stateSubs) cb(structuredClone(state));
}

export const mockIpc: Ipc = {
  getState: () => Promise.resolve(structuredClone(state)),
  setGain: (t, db) => {
    const o = target(t);
    if (o) o.gainDb = db;
    return Promise.resolve();
  },
  setMute: (t, mute) => {
    const o = target(t);
    if (o) o.mute = mute;
    return Promise.resolve();
  },
  setSolo: (stripId, solo) => {
    const s = findStrip(stripId);
    if (s) s.solo = solo;
    return Promise.resolve();
  },
  setMono: (stripId, mono) => {
    const s = findStrip(stripId);
    if (s) s.mono = mono;
    return Promise.resolve();
  },
  setRoute: (stripId, bus, on) => {
    const s = findStrip(stripId);
    if (s) s.routes[bus] = on;
    return Promise.resolve();
  },
  setGateParams: (stripId, params) => {
    const s = findStrip(stripId);
    if (s) s.gate = { ...params };
    return Promise.resolve();
  },
  setCompParams: (stripId, params) => {
    const s = findStrip(stripId);
    if (s) s.comp = { ...params };
    return Promise.resolve();
  },
  setDenoiseParams: (stripId, params) => {
    const s = findStrip(stripId);
    if (s && s.kind === "hardware") s.denoise = { ...params };
    return Promise.resolve();
  },
  setDeessParams: (stripId, params) => {
    const s = findStrip(stripId);
    if (s) s.deess = { ...params };
    return Promise.resolve();
  },
  setEqParams: (t, params) => {
    const o = target(t);
    // Not structuredClone: it throws on Svelte state proxies.
    if (o) o.eq = JSON.parse(JSON.stringify(params));
    return Promise.resolve();
  },
  setBassParams: (t, params) => {
    const o = target(t);
    if (o) o.bass = { ...params };
    return Promise.resolve();
  },
  setLimiterParams: (bus, params) => {
    const b = state.buses.find((x) => x.id === bus);
    if (b) b.limiter = { ...params };
    return Promise.resolve();
  },
  setStripDevice: (stripId, hwKey) => {
    const s = findStrip(stripId);
    if (s) {
      s.hwKey = hwKey;
      s.online = true;
    }
    return Promise.resolve();
  },
  setBusTarget: (bus, hwKey) => {
    const b = state.buses.find((x) => x.id === bus);
    if (b) {
      b.targetHwKey = hwKey;
      b.online = true;
    }
    return Promise.resolve();
  },
  setFx: (t, on) => {
    mockFx(t, on);
    return Promise.resolve();
  },
  showFx: (t) => {
    mockFx(t, true);
    return Promise.resolve();
  },
  setDefaultOutput: (on) => {
    state.takeDefaultOutput = on;
    return Promise.resolve();
  },
  getAutostart: () => Promise.resolve(mockAutostart),
  setAutostart: (on) => {
    mockAutostart = on;
    return Promise.resolve();
  },
  repair: () => {
    location.reload();
    return Promise.resolve();
  },
  listBackups: () =>
    Promise.resolve([...backups].map(([name, b]) => ({ name, savedMs: b.savedMs })).sort((a, b) => b.savedMs - a.savedMs)),
  saveBackup: (name, ui) => {
    if (backups.has(name)) return Promise.reject(`There is already a backup called “${name}”.`);
    backups.set(name, { savedMs: Date.now(), ui, state: JSON.parse(JSON.stringify(state)) });
    return Promise.resolve();
  },
  restoreBackup: (name, ui) => {
    const b = backups.get(name);
    if (!b) return Promise.reject("Could not read the backup.");
    backups.set(UNDO, { savedMs: Date.now(), ui, state: JSON.parse(JSON.stringify(state)) });
    Object.assign(state, JSON.parse(JSON.stringify(b.state)));
    for (const cb of stateSubs) cb(structuredClone(state));
    return Promise.resolve({ ui: b.ui, needsRestart: false });
  },
  importBackup: (fileName, text) => {
    // No TOML parser here: any non-empty file stands in for a backup of the
    // current mixer.
    if (!text.trim()) return Promise.reject("That file is damaged or is not a linuxmeeter backup.");
    const base = fileName.replace(/\.toml$/, "").replace(/[/\\]/g, "_").slice(0, 54).trim() || "Imported";
    let name = base;
    for (let n = 2; backups.has(name); n++) name = `${base} (${n})`;
    backups.set(name, { savedMs: Date.now(), ui: {}, state: JSON.parse(JSON.stringify(state)) });
    return Promise.resolve(name);
  },
  deleteBackup: (name) => {
    backups.delete(name);
    return Promise.resolve();
  },
  openBackupFolder: () => Promise.resolve(),
  onMeters: (cb) => {
    meterSubs.add(cb);
    startSim();
    return () => meterSubs.delete(cb);
  },
  onStateChanged: (cb) => {
    stateSubs.add(cb);
    return () => stateSubs.delete(cb);
  },
};
