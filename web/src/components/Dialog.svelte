<script lang="ts">
  // A dialog over the page (player cards, box scores, lists): the browser's
  // own modal, so the page behind can't be reached, focus stays inside, and
  // dialogs stack (a player's card over a box score). It takes focus when it
  // opens and gives it back when it closes; Escape or a click outside
  // closes it. `title` puts a bar with a close button on top; without one,
  // give `label` and a close button in the content.
  import { onMount, type Snippet } from "svelte";

  type Props = {
    onclose: () => void;
    title?: string;
    label?: string;
    /** Widest it gets. */
    width?: string;
    /**
     * Pins the top edge where a dialog this tall would sit centered, so it
     * stays put when what's inside changes height. The content scrolls itself.
     */
    pin?: string;
    /** On cream, like a card, instead of felt. */
    card?: boolean;
    children: Snippet;
  };
  let { onclose, title = "", label = title, width = "58rem", pin, card = false, children }: Props = $props();

  let el: HTMLDialogElement;
  onMount(() => {
    const from = document.activeElement;
    el.showModal();
    el.focus();
    return () => {
      if (from instanceof HTMLElement && from.isConnected) from.focus({ preventScroll: true });
    };
  });
</script>

<!-- svelte-ignore a11y_no_noninteractive_element_interactions, a11y_click_events_have_key_events -->
<dialog
  bind:this={el}
  class:card
  tabindex="-1"
  aria-label={label}
  style:--width={width}
  class:pinned={pin !== undefined}
  style:--pin={pin}
  oncancel={(e) => {
    e.preventDefault();
    onclose();
  }}
  {onclose}
  onclick={(e) => e.target === el && onclose()}
>
  <div class="frame">
    {#if title}
      <header>
        <h2 class="bc">{title}</h2>
        <button class="close" onclick={onclose} aria-label="Close">✕</button>
      </header>
    {/if}
    <div class="content" class:padded={title !== ""}>{@render children()}</div>
  </div>
</dialog>

<style>
  dialog {
    width: min(var(--width), calc(100vw - 1.5rem));
    max-width: none;
    max-height: calc(100dvh - 2rem);
    margin: auto;
    padding: 0;
    overflow: hidden;
    color: var(--ink);
    background: var(--felt-dark);
    border: 1px solid rgba(255, 255, 255, 0.18);
    border-radius: 10px;
    outline: none;
    box-shadow: 0 20px 50px rgba(0, 0, 0, 0.6);
  }
  dialog.card {
    color: #1c1c1c;
    background: #f4efe1;
    border: none;
  }
  dialog::backdrop {
    background: rgba(0, 0, 0, 0.6);
  }
  .frame {
    display: flex;
    flex-direction: column;
    max-height: calc(100dvh - 2rem);
  }
  .pinned {
    --top: max(1rem, calc((100dvh - var(--pin)) / 2));
    margin-top: var(--top);
  }
  .pinned,
  .pinned .frame {
    max-height: calc(100dvh - var(--top) - 1rem);
  }
  .pinned .content {
    overflow: hidden;
  }
  /* On a phone everything stacks, so it starts at the top. */
  @media (max-width: 640px) {
    .pinned {
      --top: 1rem;
    }
  }
  header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 1rem;
    padding: 0.5rem 0.9rem;
    background: rgba(0, 0, 0, 0.28);
  }
  h2 {
    margin: 0;
    font-size: var(--t-lg);
    color: var(--gold);
  }
  .content {
    display: flex;
    flex-direction: column;
    min-height: 0;
    overflow: auto;
  }
  .content.padded {
    display: block;
    padding: 0.8rem 0.9rem 1rem;
  }
</style>
