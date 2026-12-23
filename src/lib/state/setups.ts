/** Saved setups are backups: every mixer setting plus the display preferences. */
import { ipc } from "../ipc";
import { exportPrefs, importPrefs } from "./prefs";

/** Restore one by name. The engine keeps the current state as "Before last
 *  restore" first. Resolves to false when the app is restarting to finish. */
export async function loadSetup(name: string): Promise<boolean> {
  const r = await ipc.restoreBackup(name, exportPrefs());
  importPrefs(r.ui);
  if (r.needsRestart) await ipc.repair();
  return !r.needsRestart;
}
