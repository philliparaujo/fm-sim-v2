<script lang="ts">
  // The commentary's settings, in the game's ⚙ menu: heard (with captions
  // or without), captions only, or off, and whose voices they have.
  import { onMount } from "svelte";
  import { BOOTH } from "../lib/booth/segments";
  import { boothVoices, castVoices, onVoices, type BoothPrefs } from "../lib/booth/voice";

  type Props = { prefs: BoothPrefs; onchange: (p: BoothPrefs) => void };
  let { prefs, onchange }: Props = $props();

  let voices = $state.raw(boothVoices());
  onMount(() => onVoices(() => (voices = boothVoices())));
  const cast = $derived((void voices, castVoices(prefs.voices)));
  /** "Microsoft Ryan Online (Natural) - English (United Kingdom)" → "Ryan Natural". */
  const short = (v: SpeechSynthesisVoice) =>
    v.name
      .replace(/^(Microsoft|Google) (?=\w+ (Online|-|Desktop))/, "")
      .replace(/^Google UK English/, "UK")
      .replace(/ - English.*| Online| Desktop/g, "")
      .replace(/[()]/g, "") + (v.localService ? "" : " (online)");
</script>

<div class="setting" title="{BOOTH[0]} calls the game and {BOOTH[1]} explains it">
  Commentary
  <div class="group">
    {#each [["voice", "Voice"], ["captions", "Captions"], ["off", "Off"]] as const as [mode, label] (mode)}
      <button class:active={prefs.mode === mode} onclick={() => onchange({ ...prefs, mode })}>{label}</button>
    {/each}
  </div>
</div>
{#if prefs.mode === "voice"}
  {#if voices.length}
    <div class="setting" title="What they say, on the screen as they say it">
      Captions too
      <div class="group">
        {#each [[true, "On"], [false, "Off"]] as const as [captions, label] (label)}
          <button class:active={prefs.captions === captions} onclick={() => onchange({ ...prefs, captions })}>{label}</button>
        {/each}
      </div>
    </div>
    {#each [0, 1] as const as k (k)}
      <label class="setting" title="Your browser sends an online voice the text of each line to read">
        {BOOTH[k]}
        <select
          value={cast[k]?.name ?? ""}
          onchange={(e) => onchange({ ...prefs, voices: k === 0 ? [e.currentTarget.value, prefs.voices[1]] : [prefs.voices[0], e.currentTarget.value] })}
        >
          {#each voices as v (v.name)}<option value={v.name}>{short(v)}</option>{/each}
        </select>
      </label>
    {/each}
  {:else}
    <p class="muted">This browser has no English voices, so you'll get captions.</p>
  {/if}
{/if}

<style>
  .setting {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 0.8rem;
    font-size: var(--t-sm);
    white-space: nowrap;
  }
  .group {
    display: flex;
  }
  .group button {
    border-radius: 0;
  }
  .group button:first-child {
    border-radius: 3px 0 0 3px;
  }
  .group button:last-child {
    border-radius: 0 3px 3px 0;
  }
  .group button + button {
    border-left: none;
  }
  select {
    width: 9.5rem;
    font-size: var(--t-sm);
  }
  p {
    margin: 0;
    font-size: var(--t-xs);
  }
</style>
