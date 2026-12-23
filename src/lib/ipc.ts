/** The ONLY file that talks to the backend. Everything else imports `ipc`.
 *
 * In a browser (no Tauri runtime) or with VITE_MOCK=1 the mock backend is
 * used, so `pnpm dev` gives a fully animated console for design iteration.
 */
import type { AppState, BassParams, BusId, CompParams, DeessParams, DenoiseParams, EqParams, GateParams, LimiterParams, MeterFrame } from "./types";
import { mockIpc } from "./mock";

export type Target = { strip: number } | { bus: BusId };

export interface BackupInfo {
  name: string;
  savedMs: number;
}

/** Display preferences, carried inside a backup (see state/prefs.ts). */
export type UiPrefs = Record<string, string>;

export interface Ipc {
  getState(): Promise<AppState>;
  setGain(target: Target, db: number): Promise<void>;
  setMute(target: Target, mute: boolean): Promise<void>;
  setSolo(stripId: number, solo: boolean): Promise<void>;
  setMono(stripId: number, mono: boolean): Promise<void>;
  setRoute(stripId: number, bus: BusId, on: boolean): Promise<void>;
  setGateParams(stripId: number, params: GateParams): Promise<void>;
  setCompParams(stripId: number, params: CompParams): Promise<void>;
  setDenoiseParams(stripId: number, params: DenoiseParams): Promise<void>;
  setDeessParams(stripId: number, params: DeessParams): Promise<void>;
  setEqParams(target: Target, params: EqParams): Promise<void>;
  setBassParams(target: Target, params: BassParams): Promise<void>;
  setLimiterParams(bus: BusId, params: LimiterParams): Promise<void>;
  setStripDevice(stripId: number, hwKey: string): Promise<void>;
  setBusTarget(bus: BusId, hwKey: string): Promise<void>;
  setDefaultOutput(on: boolean): Promise<void>;
  /** Plugin rack on/off: starts Carla and routes through it, or saves and closes it. */
  setFx(target: Target, on: boolean): Promise<void>;
  /** Show the plugin rack's window (switching the rack on if needed). */
  showFx(target: Target): Promise<void>;
  getAutostart(): Promise<boolean>;
  setAutostart(on: boolean): Promise<void>;
  /** Restart the mixer and rebuild all audio from the saved settings. */
  repair(): Promise<void>;
  /** Newest first. */
  listBackups(): Promise<BackupInfo[]>;
  saveBackup(name: string, ui: UiPrefs): Promise<void>;
  /** Applies the mixer settings and returns the display preferences for the
   *  caller to apply. `ui` is the current ones, for the automatic undo copy.
   *  `needsRestart`: the backup has other strips or buses; finish with repair(). */
  restoreBackup(name: string, ui: UiPrefs): Promise<{ ui: UiPrefs; needsRestart: boolean }>;
  /** Copies a backup file picked from anywhere into the backups folder and
   *  returns the name it got there, ready for restoreBackup(). Rejects a file
   *  that is not a linuxmeeter backup without copying it. */
  importBackup(fileName: string, text: string): Promise<string>;
  deleteBackup(name: string): Promise<void>;
  openBackupFolder(): Promise<void>;
  /** Subscribe to meter frames; returns unsubscribe. */
  onMeters(cb: (frame: MeterFrame) => void): () => void;
  /** Backend-initiated state changes (device hotplug, external volume change…). */
  onStateChanged(cb: (state: AppState) => void): () => void;
}

export const IS_TAURI = "__TAURI_INTERNALS__" in window;
export const IS_MOCK = !!import.meta.env.VITE_MOCK || !IS_TAURI;

function tauriIpc(): Ipc {
  // Dynamic import keeps @tauri-apps/api out of the browser mock path.
  const core = import("@tauri-apps/api/core");
  const event = import("@tauri-apps/api/event");
  const invoke = async <T>(cmd: string, args?: Record<string, unknown>): Promise<T> =>
    (await core).invoke<T>(cmd, args);

  return {
    getState: () => invoke("get_state"),
    setGain: (target, db) => invoke("set_gain", { target, db }),
    setMute: (target, mute) => invoke("set_mute", { target, mute }),
    setSolo: (stripId, solo) => invoke("set_solo", { stripId, solo }),
    setMono: (stripId, mono) => invoke("set_mono", { stripId, mono }),
    setRoute: (stripId, bus, on) => invoke("set_route", { stripId, bus, on }),
    setGateParams: (stripId, params) => invoke("set_gate_params", { stripId, params }),
    setCompParams: (stripId, params) => invoke("set_comp_params", { stripId, params }),
    setDenoiseParams: (stripId, params) => invoke("set_denoise_params", { stripId, params }),
    setDeessParams: (stripId, params) => invoke("set_deess_params", { stripId, params }),
    setEqParams: (target, params) => invoke("set_eq_params", { target, params }),
    setBassParams: (target, params) => invoke("set_bass_params", { target, params }),
    setLimiterParams: (bus, params) => invoke("set_limiter_params", { bus, params }),
    setStripDevice: (stripId, hwKey) => invoke("set_strip_device", { stripId, hwKey }),
    setBusTarget: (bus, hwKey) => invoke("set_bus_target", { bus, hwKey }),
    setDefaultOutput: (on) => invoke("set_default_output", { on }),
    setFx: (target, on) => invoke("set_fx", { target, on }),
    showFx: (target) => invoke("show_fx", { target }),
    getAutostart: () => invoke("get_autostart"),
    setAutostart: (on) => invoke("set_autostart", { on }),
    repair: () => invoke("repair"),
    listBackups: () => invoke("list_backups"),
    saveBackup: (name, ui) => invoke("save_backup", { name, ui }),
    restoreBackup: (name, ui) => invoke("restore_backup", { name, ui }),
    importBackup: (fileName, text) => invoke("import_backup", { fileName, text }),
    deleteBackup: (name) => invoke("delete_backup", { name }),
    openBackupFolder: () => invoke("open_backup_folder"),
    onMeters: (cb) => {
      const un = event.then((e) => e.listen<MeterFrame>("meters", (ev) => cb(ev.payload)));
      return () => void un.then((f) => f());
    },
    onStateChanged: (cb) => {
      const un = event.then((e) => e.listen<AppState>("state_changed", (ev) => cb(ev.payload)));
      return () => void un.then((f) => f());
    },
  };
}

export const ipc: Ipc = IS_MOCK ? mockIpc : tauriIpc();
