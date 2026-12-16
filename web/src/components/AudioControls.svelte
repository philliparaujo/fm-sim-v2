<script lang="ts">
  // Volume, mute and music (Q4): saved between visits.
  import { onMount } from "svelte";
  import { sound } from "../lib/audio";

  let settings = $state({ ...sound.settings });
  onMount(() => sound.onChange(() => (settings = { ...sound.settings })));
</script>

<div class="audio" role="group" aria-label="Audio">
  <button
    class:active={!settings.muted}
    title={settings.muted ? "Sound off" : "Sound on"}
    onclick={() => {
      sound.unlock();
      sound.set({ muted: !settings.muted });
    }}
  >
    {settings.muted ? "🔇" : "🔊"}
  </button>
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
  <button
    class:active={settings.music}
    title="Menu music"
    onclick={() => {
      sound.unlock();
      sound.set({ music: !settings.music });
    }}>♫</button
  >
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
