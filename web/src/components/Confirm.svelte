<script lang="ts">
  // Asks before something that can't be taken back: what will happen, a way
  // out, and a button that says what it does.
  import type { Snippet } from "svelte";
  import Dialog from "./Dialog.svelte";

  type Props = {
    title: string;
    /** What the button does ("Sim to the final"). */
    yes: string;
    no?: string;
    onyes: () => void;
    onclose: () => void;
    children: Snippet;
  };
  let { title, yes, no = "Cancel", onyes, onclose, children }: Props = $props();
</script>

<Dialog {title} width="27rem" {onclose}>
  {@render children()}
  <div class="ask">
    <button onclick={onclose}>{no}</button>
    <button
      class="primary"
      onclick={() => {
        // First the act: closing clears what the page was asking about.
        onyes();
        onclose();
      }}>{yes}</button
    >
  </div>
</Dialog>

<style>
  .ask {
    display: flex;
    flex-wrap: wrap;
    justify-content: flex-end;
    gap: 0.5rem;
    margin-top: 1rem;
  }
</style>
