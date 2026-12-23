<script lang="ts">
  /** Quick switch between saved setups (the same files as the BACKUP panel). */
  import { ipc, type BackupInfo } from "../lib/ipc";
  import { loadSetup } from "../lib/state/setups";
  import { ui } from "../lib/state/ui.svelte";
  import Popover from "./Popover.svelte";

  let setups = $state.raw<BackupInfo[]>([]);
  let busy = $state(false);
  let error = $state<string | null>(null);
  /** Loading changes volumes and mutes at once, so it takes a second click. */
  let asking = $state<string | null>(null);

  async function refresh() {
    asking = null;
    error = null;
    try {
      setups = await ipc.listBackups();
    } catch (e) {
      error = String(e);
    }
  }

  async function pick(name: string, close: () => void) {
    if (asking !== name) {
      asking = name;
      return;
    }
    busy = true;
    try {
      await loadSetup(name);
      close();
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    } finally {
      busy = false;
      asking = null;
    }
  }
</script>

<Popover label="SETUPS" title="Switch between saved setups" onopen={() => void refresh()}>
  {#snippet children(close)}
    {#each setups as s (s.name)}
      <button class="mitem" class:sure={asking === s.name} disabled={busy} title="Load “{s.name}”" onclick={() => void pick(s.name, close)}>
        <span>{asking === s.name ? `Load “${s.name}”?` : s.name}</span>
      </button>
    {:else}
      <p>No saved setups yet.</p>
    {/each}
    {#if error}<p role="alert">{error}</p>{/if}
    <hr />
    <button class="mitem" onclick={() => { ui.side = "backup"; close(); }}>Save or manage setups…</button>
  {/snippet}
</Popover>

<style>
  p {
    padding: 6px 8px;
    font-size: 11px;
    color: var(--text-2);
  }
  .sure {
    color: var(--accent);
  }
  hr {
    border: none;
    height: 1px;
    margin: 4px 0;
    background: var(--border-1);
  }
</style>
