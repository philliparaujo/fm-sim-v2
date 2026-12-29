<script lang="ts">
  // The card that comes up at once by a team's tag (`TeamTag`) when it's
  // pointed at, or when the keyboard reaches the button it's in: logo, full
  // name, record. One for the whole app; a popover, so it shows over
  // dialogs too.
  import { record, type Session } from "../lib/league";
  import TeamLogo from "./TeamLogo.svelte";

  let { session, rev }: { session: Session; rev: number } = $props();

  let el: HTMLDivElement;
  let team = $state<number | null>(null);
  let at = $state("");
  const t = $derived((void rev, team === null ? null : (session.teams[team] ?? null)));

  function show(tag: Element | null) {
    if (!(tag instanceof HTMLElement) || tag.dataset.team === undefined) return hide();
    team = Number(tag.dataset.team);
    const r = tag.getBoundingClientRect();
    const above = r.top > 70;
    at = `left:${Math.max(8, Math.min(r.left, innerWidth - 270))}px; ${above ? `bottom:${innerHeight - r.top + 5}px` : `top:${r.bottom + 5}px`}`;
    // Shown again, it goes over whatever dialog opened since.
    if (el.matches(":popover-open")) el.hidePopover();
    el.showPopover();
  }
  function hide() {
    if (team === null) return;
    team = null;
    el.hidePopover();
  }
  function over(e: PointerEvent) {
    const target = e.target as Element;
    // A tap on a button's tag presses the button.
    if (e.pointerType === "touch" && target.closest("button")) return hide();
    const tag = target.closest(".team-tag[data-team]");
    if (tag) show(tag);
    else hide();
  }
  function focused(e: FocusEvent) {
    const target = e.target as Element;
    const tags = target.matches?.("button:focus-visible") ? target.querySelectorAll(".team-tag[data-team]") : [];
    if (tags.length === 1) show(tags[0]);
    else hide();
  }
</script>

<svelte:window onpointerover={over} onfocusin={focused} onscrollcapture={hide} onpointerdown={hide} />

<div class="card" bind:this={el} popover="manual" style={at} role="tooltip">
  {#if t}
    <TeamLogo team={t} size="2.2rem" />
    <span><b>{t.name}</b><small>{record(t.record)} · {session.divisionName(t.division)}</small></span>
  {/if}
</div>

<style>
  .card {
    position: fixed;
    inset: auto;
    margin: 0;
    padding: 0.4rem 0.6rem;
    pointer-events: none;
    color: #1c1c1c;
    background: #f4efe1;
    border: none;
    border-radius: 6px;
    box-shadow: 0 6px 18px rgba(0, 0, 0, 0.5);
  }
  .card:popover-open {
    display: flex;
    align-items: center;
    gap: 0.5rem;
  }
  span {
    display: grid;
  }
  small {
    color: #555;
  }
</style>
