<script lang="ts">
  // Volume and mute (Q4): saved between visits. `slider` off, it's the mute
  // button alone, for a bar that has the volume in a menu.
  import { onMount } from "svelte";
  import { sound } from "../lib/audio";

  let { slider = true }: { slider?: boolean } = $props();

  let settings = $state({ ...sound.settings });
  onMount(() => sound.onChange(() => (settings = { ...sound.settings })));
</script>

<div class="audio" role="group" aria-label="Audio">
  <button
    class:active={!settings.muted}
    title={settings.muted ? "Sound is off: turn it on" : "Sound is on: mute it"}
    aria-label={settings.muted ? "Turn the sound on" : "Mute"}
    onclick={() => {
      sound.unlock();
      sound.set({ muted: !settings.muted });
    }}
  >
    {settings.muted ? "🔇" : "🔊"}
  </button>
  {#if slider}
    <input
      type="range"
      min="0"
      max="1"
      step="0.05"
      value={settings.volume}
      aria-label="Volume"
      oninput={(e) => {
        sound.unlock();
        sound.set({ volume: Number(e.currentTarget.value), muted: false });
      }}
    />
  {/if}
</div>

<style>
  .audio {
    display: flex;
    align-items: center;
    gap: 0.3rem;
  }
  input {
    width: 5rem;
    padding: 0;
    accent-color: var(--gold);
  }
  button {
    padding: 0.2rem 0.45rem;
  }
</style>
