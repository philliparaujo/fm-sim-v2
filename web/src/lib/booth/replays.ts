// The booth over the best plays of the week and the season: one play by
// itself, with no game around it. Michaels leads in with its number and
// calls it as he would live, and one of them has a last word. What a whole
// game would tell (the box score, the drives) isn't known here, so nothing
// that needs it comes up.

import type { Names, SavedPlay, TeamStats } from "../league";
import type { PlayInfo, PlayLog } from "../sim";
import type { Box, Rec } from "./book.ts";
import { Booth, type Voice } from "./booth.ts";
import { groupOf, type Desk, type Man } from "./desk.ts";
import { markOf } from "./names.ts";
import type { PhraseBook } from "./words.ts";

/** Everybody in the play the desk doesn't know (he's changed teams since), from the league's list of names. */
function fillDesk(desk: Desk, info: PlayInfo, names: Names) {
  for (const p of info.players) {
    const n = names[String(p.id)];
    if (desk.men.has(p.id) || !n) continue;
    const [name, , position, , ovr, pct] = n;
    const man: Man = {
      id: p.id,
      name,
      last: markOf(p.id),
      surname: name.slice(name.lastIndexOf(" ") + 1),
      position,
      group: groupOf(position),
      team: desk.sides[p.team === 0 ? 0 : 1].id,
      ovr,
      pct,
      rookie: false,
      drafted: null,
      out: 0,
      traits: [],
      season: null,
    };
    desk.men.set(p.id, man);
  }
}

const empty = (score: [number, number]): Box => ({ score, stats: [{} as TeamStats, {} as TeamStats], players: [[], []], injuries: [] });

/** A booth for one saved play, which has begun to call it. `log` is the play's as it will end (`Clip.ahead`). */
export function callClip(
  desk: Desk,
  names: Names,
  saved: SavedPlay,
  info: PlayInfo,
  log: PlayLog,
  voice: Voice,
  talk: PhraseBook,
  place: { rank: number; of: "week" | "season" },
): Booth {
  fillDesk(desk, info, names);
  const booth = new Booth(desk, voice, { key: true, talk });
  const record = saved.record as Rec;
  booth.clip({ info, log, record, before: empty(record.before), after: empty(record.score), missed: [], fourth: null }, place);
  return booth;
}
