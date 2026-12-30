// One line of play-by-play for a sim event ("Caught by WR1 (2.1 yd open)"),
// with the time since the snap. `labels` names the on-field slots.

import type { PlayEvent } from "./sim";

export function describe(e: PlayEvent, labels: string[], tickHz: number): string | null {
  const who = (key: string) => labels[Number(e[key])] ?? "?";
  const at = `${(e.tick / tickHz).toFixed(1)}s`;
  const text = (() => {
    switch (e.type) {
      case "Snap":
        return "Snap";
      case "Handoff":
        return `Handoff to ${who("to")}`;
      case "Keep":
        return `${who("qb")} keeps it`;
      case "Pitch":
        return `${who("from")} pitches to ${who("to")}`;
      case "Throw":
        return `${who("passer")} throws to ${who("target")} (${String(e.trajectory)}, ${String(e.placement)})`;
      case "Jam":
        return e.won ? `${who("defender")} jams ${who("receiver")}` : `${who("receiver")} beats the jam`;
      case "ThrowAway":
        return `${who("passer")} throws it away`;
      case "Catch":
        return e.contested
          ? `Contested catch by ${who("player")}`
          : `Caught by ${who("player")} (${Number(e.separation).toFixed(1)} yd open)`;
      case "Fingertips":
        return `Off ${who("player")}'s fingertips`;
      case "Tip":
        return `Tipped by ${who("player")}`;
      case "PunchOut":
        return `${who("player")} punches it away from ${who("receiver")}`;
      case "KnockedLoose":
        return `${who("by")} knocks it loose from ${who("player")}`;
      case "CaughtOutOfBounds":
        return `${who("player")} catches it out of bounds`;
      case "Drop":
        return `Dropped by ${who("player")}`;
      case "Breakup":
        return `Broken up by ${who("player")}`;
      case "Batted":
        return `Batted down by ${who("player")}`;
      case "Interception":
        return `Intercepted by ${who("player")}`;
      case "Shed":
        return `${who("player")} sheds ${who("blocker")}`;
      case "BeatBlock":
        return `${who("rusher")} beats ${who("blocker")} with a ${String(e.using)}`;
      case "Pressure":
        return `Pressure from ${who("by")}`;
      case "Scramble":
        return `${who("passer")} scrambles`;
      case "Slide":
        return `${who("carrier")} slides ahead of ${who("ahead_of")}`;
      case "Duel": {
        const mv = String(e.mv);
        const tries = mv === "run through" ? `${who("carrier")} runs at ${who("defender")}` : `${who("carrier")} tries a ${mv} on ${who("defender")}`;
        const res: Record<string, string> = {
          escaped: `${who("defender")} misses (${String(e.tech)})`,
          wrapped: `${who("defender")} wraps him up`,
          gang: `${who("defender")} piles on`,
          down: `${who("defender")} brings him down (${String(e.tech)})`,
          pushed: `${who("defender")} pushes him out`,
        };
        const result = String(e.result);
        if (result === "gang") return res.gang;
        if (result === "broke free") return `${who("carrier")} breaks free from ${who("defender")}`;
        return `${tries}: ${res[result] ?? result}`;
      }
      case "Fumble":
        return `FUMBLE! ${who("by")} knocks it from ${who("carrier")}`;
      case "Recovery":
        return e.scoop ? `${who("player")} scoops it up` : `${who("player")} recovers`;
      case "Tackle":
        return `Tackled by ${who("tackler")}`;
      case "Sack":
        return `Sacked by ${who("by")}`;
      case "OutOfBounds":
        return "Out of bounds";
      case "Touchdown":
        return "Touchdown";
      case "Safety":
        return "Safety";
      case "Incomplete":
        return "Incomplete";
      case "Kick":
        return `${who("kicker")}: ${String(e.kind)}`;
      case "Blocked":
        return `BLOCKED by ${who("by")}`;
      case "KickCatch":
        return e.fair ? `Fair catch by ${who("player")}` : `Fielded by ${who("player")}`;
      case "Muff":
        return `MUFFED by ${who("player")}`;
      case "FieldGoal":
        return e.good ? "It's good" : "No good";
      case "Touchback":
        return "Touchback";
      case "Downed":
        return Number(e.player) === 255 ? "Comes to rest" : `Downed by ${who("player")}`;
      case "Kneel":
        return "Kneel";
      case "Spike":
        return "Spiked to stop the clock";
      default:
        return null;
    }
  })();
  return text && `${at}  ${text}`;
}
