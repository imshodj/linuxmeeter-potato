<script lang="ts">
  import DeviceSelect from "./DeviceSelect.svelte";

  interface Option {
    value: string;
    label: string;
  }
  interface Props {
    label: string;
    busBadge?: string;
    deviceValue: string | null;
    deviceDisplay: string;
    deviceOptions: Option[];
    ondevicechange?: (value: string) => void;
    deviceDisabled?: boolean;
    /** Shows a collapse button when given. */
    oncollapse?: () => void;
  }
  let { label, busBadge, deviceValue, deviceDisplay, deviceOptions, ondevicechange, deviceDisabled, oncollapse }: Props = $props();
</script>

<div class="head">
  <div class="nrow">
    {#if busBadge}<span class="busid">{busBadge}</span>{/if}
    <div class="name">{label}</div>
    {#if oncollapse}
      <button class="collapse" title="Collapse {label}" aria-label="Collapse {label}" aria-expanded="true" onclick={oncollapse}>
        <svg width="10" height="10" viewBox="0 0 10 10" fill="none">
          <path d="M6 2.5L3.5 5L6 7.5" stroke="currentColor" stroke-width="1.25" />
        </svg>
      </button>
    {/if}
  </div>
  <DeviceSelect
    value={deviceValue}
    display={deviceDisplay}
    options={deviceOptions}
    onchange={ondevicechange}
    disabled={deviceDisabled}
  />
</div>

<style>
  .head {
    display: flex;
    flex-direction: column;
    gap: 5px;
  }
  .nrow {
    display: flex;
    align-items: baseline;
    gap: 6px;
    min-width: 0;
  }
  .busid {
    font: 600 10px var(--mono);
    letter-spacing: 0.08em;
    color: var(--accent);
  }
  .name {
    font-size: 12px;
    font-weight: 600;
    color: var(--text-1);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .collapse {
    flex: none;
    align-self: center;
    width: 20px;
    height: 18px;
    /* Taller than the name; must not push the row down. */
    margin: -2px -4px -2px auto;
    display: flex;
    align-items: center;
    justify-content: center;
    border-radius: 2px;
    color: var(--text-3);
  }
  .collapse:hover {
    background: var(--bg-4);
    color: var(--text-1);
  }
  :global([data-touch]) .collapse {
    width: 44px;
    height: 32px;
    margin: -4px -4px -4px auto;
  }
</style>
