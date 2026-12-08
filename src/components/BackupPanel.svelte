<script lang="ts">
  import { onMount } from "svelte";
  import { ipc, type BackupInfo } from "../lib/ipc";
  import { exportPrefs, importPrefs } from "../lib/state/prefs";
  import SidePanel from "./SidePanel.svelte";

  let backups = $state.raw<BackupInfo[]>([]);
  let name = $state("");
  let busy = $state(false);
  let note = $state<{ text: string; bad: boolean } | null>(null);
  /** The button waiting for its second click. */
  let asking = $state<string | null>(null);

  const refresh = async () => {
    backups = await ipc.listBackups();
  };
  onMount(() => void run(refresh));

  /** One action at a time, with its outcome shown. */
  async function run(action: () => Promise<unknown>, done?: string) {
    if (busy) return;
    busy = true;
    asking = null;
    try {
      await action();
      note = done ? { text: done, bad: false } : null;
    } catch (e) {
      note = { text: e instanceof Error ? e.message : String(e), bad: true };
    } finally {
      busy = false;
    }
  }

  /** "2026-12-07 19.45.10": sorts well, and is a valid file name anywhere. */
  function stamp(): string {
    const d = new Date();
    const p = (n: number) => String(n).padStart(2, "0");
    return `${d.getFullYear()}-${p(d.getMonth() + 1)}-${p(d.getDate())} ${p(d.getHours())}.${p(d.getMinutes())}.${p(d.getSeconds())}`;
  }

  function save(e: SubmitEvent) {
    e.preventDefault();
    const as = name.trim() || stamp();
    void run(async () => {
      await ipc.saveBackup(as, exportPrefs());
      name = "";
      await refresh();
    }, `Saved “${as}”.`);
  }

  /** Restoring changes volumes and mutes at once and deleting is final, so
   *  both take a second click. */
  function confirmed(key: string): boolean {
    if (asking === key) return true;
    asking = key;
    return false;
  }

  function restore(b: BackupInfo) {
    if (!confirmed(`restore ${b.name}`)) return;
    void run(async () => {
      const r = await ipc.restoreBackup(b.name, exportPrefs());
      importPrefs(r.ui);
      if (r.needsRestart) await ipc.repair();
      else await refresh();
    }, `Restored “${b.name}”. To undo, restore “Before last restore”.`);
  }

  function remove(b: BackupInfo) {
    if (!confirmed(`delete ${b.name}`)) return;
    void run(async () => {
      await ipc.deleteBackup(b.name);
      await refresh();
    }, `Deleted “${b.name}”.`);
  }
</script>

<SidePanel title="Backup">
  {#snippet actions()}
    <button class="btn" title="Open the folder the backups are in, to copy them elsewhere or add some" onclick={() => run(() => ipc.openBackupFolder())}>
      FOLDER
    </button>
  {/snippet}

  <form onsubmit={save}>
    <input bind:value={name} maxlength="60" placeholder="Name (optional)" aria-label="Backup name" spellcheck="false" />
    <button class="btn" type="submit" disabled={busy}>SAVE</button>
  </form>
  <p>Saves every mixer setting, plus your colors and layout.</p>

  {#if note}
    <p class="note" class:bad={note.bad} role="status">{note.text}</p>
  {/if}

  <ul>
    {#each backups as b (b.name)}
      <li>
        <div class="name" title={b.name}>{b.name}</div>
        <div class="row">
          <span class="when">{new Date(b.savedMs).toLocaleString([], { dateStyle: "short", timeStyle: "short" })}</span>
          <button class="btn" class:sure={asking === `restore ${b.name}`} disabled={busy} onclick={() => restore(b)}>
            {asking === `restore ${b.name}` ? "SURE?" : "RESTORE"}
          </button>
          <button class="btn" class:sure={asking === `delete ${b.name}`} disabled={busy} onclick={() => remove(b)}>
            {asking === `delete ${b.name}` ? "SURE?" : "DELETE"}
          </button>
        </div>
      </li>
    {:else}
      <li class="none">No backups yet</li>
    {/each}
  </ul>
</SidePanel>

<style>
  form {
    display: flex;
    gap: 6px;
  }
  form input {
    flex: 1;
  }
  form .btn {
    height: 24px;
  }
  p {
    font-size: 11px;
    line-height: 1.4;
    color: var(--text-2);
    overflow-wrap: anywhere;
  }
  .note {
    color: var(--text-1);
    border-left: 2px solid var(--accent);
    padding-left: 8px;
  }
  .note.bad {
    border-color: var(--mute);
  }
  ul {
    list-style: none;
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  li {
    padding: 8px;
    background: var(--bg-1);
    border: 1px solid var(--border-0);
    border-radius: 2px;
  }
  .none {
    font-size: 11px;
    color: var(--text-2);
    text-align: center;
  }
  .name {
    font-size: 12px;
    font-weight: 600;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .row {
    display: flex;
    align-items: center;
    gap: 4px;
    margin-top: 6px;
  }
  .row .btn {
    padding: 0;
    width: 60px;
  }
  .when {
    flex: 1;
    font-size: 10px;
    color: var(--text-2);
  }
  .row .btn.sure {
    background: var(--mute);
    border-color: var(--mute);
    color: var(--on-mute);
  }
</style>
