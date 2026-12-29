<script lang="ts">
  // A button that opens a small panel of choices above it. Escape, a click
  // outside or `close()` (handed to the content) shuts it.
  import type { Snippet } from "svelte";

  type Props = {
    label: string;
    title?: string;
    /** For a button that's only a symbol. */
    aria?: string;
    disabled?: boolean;
    children: Snippet<[() => void]>;
  };
  let { label, title = "", aria, disabled = false, children }: Props = $props();

  let open = $state(false);
  let root: HTMLDivElement;
  let button: HTMLButtonElement;
  const close = () => (open = false);
</script>

<!-- Captured, so Escape shuts the menu before the page acts on it. -->
<svelte:window
  onpointerdown={(e) => open && !root.contains(e.target as Node) && close()}
  onkeydowncapture={(e) => {
    if (e.key !== "Escape" || !open) return;
    e.stopImmediatePropagation();
    close();
    button.focus();
  }}
/>

<div class="menu" bind:this={root}>
  <button bind:this={button} {title} {disabled} aria-label={aria} aria-expanded={open} class:active={open} onclick={() => (open = !open)}>{label}</button>
  {#if open}<div class="items">{@render children(close)}</div>{/if}
</div>

<style>
  .menu {
    position: relative;
  }
  .items {
    position: absolute;
    right: 0;
    bottom: calc(100% + 0.5rem);
    z-index: 20;
    display: flex;
    flex-direction: column;
    gap: 0.4rem;
    min-width: 13rem;
    padding: 0.6rem;
    background: #111713;
    border: 1px solid var(--line);
    border-radius: 6px;
    box-shadow: 0 8px 24px rgba(0, 0, 0, 0.6);
  }
</style>
