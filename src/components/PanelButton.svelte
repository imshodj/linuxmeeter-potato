<script lang="ts">
  interface Props {
    label: string;
    title: string;
    /** Lit while the effect behind the button is shaping the sound. */
    active: boolean;
    /** For buttons that show and hide something in place. */
    expanded?: boolean;
    onclick: () => void;
  }
  let { label, title, active, expanded, onclick }: Props = $props();
</script>

<button class="pbtn" class:active aria-expanded={expanded} {title} {onclick}>{label}</button>

<style>
  .pbtn {
    height: 19px;
    width: 30px;
    min-width: 0;
    padding: 0;
    overflow: hidden;
    font: 500 10px var(--mono);
    letter-spacing: 0.02em;
    background: var(--bg-3);
    color: var(--text-3);
    border: 1px solid var(--border-0);
    border-radius: 2px;
    box-shadow: inset 0 1px 0 var(--hl-top);
  }
  .pbtn:hover {
    background: var(--bg-4);
    color: var(--text-2);
  }
  .pbtn.active {
    background: var(--accent-glow);
    color: var(--accent);
    border-color: var(--accent);
  }
  :global([data-touch]) .pbtn {
    width: auto;
    height: 36px;
    font-size: 12px;
  }
</style>
