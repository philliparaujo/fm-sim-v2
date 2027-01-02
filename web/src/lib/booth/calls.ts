// The play-by-play: what AI Michaels says. He knows how the play on screen
// comes out (`Broadcast.ahead`), which is how he can pace it like a man
// who has called ten thousand of them: a routine play is one sentence that
// lands with the tackle, a big one builds to it. Nothing he says gets
// ahead of what's on screen: every line is due (`Beat.tick`) when the
// thing it's about happens.
//
// The down, the distance and the spot are on the score bug, so he leaves
// them alone unless they're the story.

import type { PlayEvent } from "../sim";
import type { Man } from "./desk.ts";
import type { Moment } from "./moment.ts";
import type { Form } from "./names.ts";
import { isTry, swings } from "./book.ts";
import { SHOUT, count, ordinal, round, some, spokenFor, upper, yards } from "./words.ts";

/** Something for him to say at a point in the play. */
export type Beat = {
  /** Ticks after the snap it's due (before it, negative). */
  tick: number;
  text: string;
  energy: number;
  /** 0 and 1 give way to anybody already talking; 2 waits for the end of the sentence; 3 cuts in. */
  pri: 0 | 1 | 2 | 3;
  /** How late it's still worth saying, s. */
  late: number;
  /** Only if there's all the time for it: it can't be cut down to a name. */
  spare?: boolean;
  /** Who did it, and the line with him in it, for when nobody has said his name on the play by then. */
  of?: Man | null;
  or?: string;
};
/** How big a play is: 0 routine, 1 worth a word, 2 big, 3 what people will remember. */
export type Heat = 0 | 1 | 2 | 3;

const HZ = 30;
/** The goal line the offense attacks. */
const GOAL_X = 110;
/** Ticks the teams are lined up before the snap. */
export const PRE_SNAP = 36;

export const quarter = (p: number): string => ["first", "second", "third", "fourth"][p - 1] ?? "overtime";
/** A field goal or an extra point, where the man with the ball is only holding it. */
const placeKick = (m: Moment) => m.kick === "Field Goal" || m.kick === "Extra Point";

export function heatOf(m: Moment): Heat {
  const r = m.result;
  const rec = m.rec;
  if (!r || !rec) return 0;
  const n = r.yards;
  const down = m.downs?.down ?? 0;
  if (isTry(rec)) return m.info.situation.startsWith("2-point") || rec.score.join() === rec.before.join() ? 2 : 0;
  if (r.outcome === "Touchdown" || r.defensive_td || r.outcome === "Safety" || rec.turnover || m.has("Blocked")) return 3;
  if (r.kick) {
    if (r.kick.kind === "Onside") return 3;
    if (r.kick.kind === "FieldGoal") return m.late ? 3 : r.kick.outcome !== "Good" || r.kick.distance >= 50 ? 2 : 1;
    return r.kick.return_yards >= 60 ? 3 : r.kick.return_yards >= 36 ? 2 : 0;
  }
  if (r.kind === "Kneel" || r.kind === "Spike") return 0;
  if (down === 4) return m.late ? 3 : 2;
  if (n >= 35) return 3;
  if (m.trick || r.outcome === "Sack" || n >= 17 || m.has("Fumble") || m.broken.length >= 3) return 2;
  if (down === 3 && m.late) return 2;
  if (m.has("Drop") && (down === 3 || (r.air_yards ?? 0) >= 15)) return 2;
  if (n >= 8 || n <= -3 || down === 3 || (m.broken.length && n >= 4) || m.has("Breakup") || (r.air_yards ?? 0) >= 25) return 1;
  return 0;
}

// ---- Before the snap ----

/** What's worth saying as they line up; usually nothing. */
export function setup(m: Moment, o: { key: boolean; newDrive: boolean; clock: string }): Beat | null {
  const t = m.talk;
  const d = m.downs;
  const at = (text: string, energy: number, pri: Beat["pri"] = 1, late = 1.2): Beat => ({ tick: -PRE_SNAP, text, energy, pri, late });
  if (m.kick) {
    const kicker = m.man(11);
    if (m.kick === "Onside Kick") return at(t.say("onside", [`Hands team's out there. Everybody knows what's coming.`, `Here comes the onside kick.`, Math.abs(m.lead) <= 16 && m.clock <= 150 && `This has to be the onside kick. It's now or never.`]), 0.6, 2, 3);
    if (m.kick === "Field Goal") return fieldGoal(m, kicker);
    // Everybody at home is wondering.
    if (m.kick === "Kickoff" && m.period === 4 && m.clock <= 200 && m.lead < 0 && m.lead >= -16) return at(t.say("kick-deep", [`No onside kick. They'll kick it deep.`, `And they're going to kick it deep.`, `It's a regular kickoff. They trust the defense.`]), 0.4, 2, 2.5);
    return null;
  }
  if (m.info.situation.startsWith("2-point")) return at(t.say("two", [`They're going for two.`, `And they want two.`, `Kicker's staying put. They're going for two.`]), 0.5, 2, 2);
  if (!d) return null;
  if (d.down === 4)
    return at(
      t.say("4th", [`And they're going for it!`, `They are not kicking. ${m.offense.city} is going for it.`, `The offense is staying out there. 4th and ${d.goal ? "goal" : d.distance}.`, d.distance <= 2 && `4th and ${d.distance}, and they want it.`, m.late && m.clock <= 300 && `Here's the ballgame, maybe. 4th and ${d.goal ? "goal" : d.distance}.`, d.yard < 60 && `No punter. ${m.offense.city} wants this one.`, !o.key && `And the offense isn't going anywhere. They'll go for it.`, d.yard >= 65 && m.lead >= -10 && `No field goal here. They're going for it.`]),
      m.late ? 0.75 : 0.5,
      2,
      2,
    );
  // Late in a game it's the clock that matters, whoever is talking.
  if (o.clock) return at(o.clock, m.late ? 0.45 : 0.3, m.period === 4 && m.clock <= 240 && Math.abs(m.lead) <= 16 ? 2 : 1, 2.5);
  if (o.key) return null;
  const nursing = m.period >= 4 && m.lead > 0 && m.clock < 120;
  if (d.down === 3 && !nursing && (m.late || t.chance(0.25))) return at(t.say("3rd", [`3rd down.`, `3rd and ${d.goal ? "goal" : d.distance}.`, d.distance >= 8 && `3rd and long.`, d.distance <= 2 && `3rd and short.`, m.late && `Big 3rd down.`, m.late && `They need this one.`, d.distance >= 8 && `A long way to go on 3rd down.`]), m.late ? 0.5 : 0.25, 1, 0.9);
  if (o.newDrive && d.down === 1 && !nursing && t.chance(0.3)) {
    const s = m.offense.city;
    return at(d.yard >= 55 ? t.say("short-field", [`${s}, with a short field.`, `Great field position here for ${s}.`]) : d.yard <= 8 ? t.say("backed-up", [`${s}, backed up against its own goal line.`, `Not much room back there for ${m.nm(m.man(5))}.`]) : t.say("drive", [`Here comes ${s}.`, `${m.nm(m.man(5))} and the ${s} offense.`, `${s} goes to work.`, `Back out comes ${m.nm(m.man(5))}.`]), 0.2);
  }
  if (d.goal && d.down === 1 && t.chance(0.6)) return at(t.say("goal", [`Knocking on the door.`, `1st and goal.`, `They can smell it from here.`]), 0.35);
  return null;
}

/** Times a clock is called out, s left in the quarter, where anybody would look up at it. */
const CLOCKS: Record<number, number[]> = { 1: [60], 2: [240, 120, 60, 30], 3: [60], 4: [480, 240, 120, 60, 30] };
/** Plays between two looks at it in a hurry-up. */
const LOOK = 3;

/** The play that wins it, when there isn't time for anything else: a first down, or the ball back, with a lead and the other side nearly out of ways to stop the clock. */
export function clinch(m: Moment): string {
  const [r, rec] = [m.result, m.rec];
  if (!r || !rec || m.period !== 4 || rec.score.join() !== rec.before.join()) return "";
  const lost = rec.turnover || (m.downs?.down === 4 && !r.kick && !rec.converted);
  const knee = r.kind === "Kneel";
  if (!lost && !rec.converted && !knee) return "";
  const k = lost ? m.d : m.o;
  const lead = rec.score[k] - rec.score[1 - k];
  // Three snaps, and what's left of theirs to stop it with.
  if (lead <= 0 || lead > 16 || (!knee && m.clock - 6 > 118 - 38 * m.info.timeouts[1 - k])) return "";
  const city = m.side(k).city;
  return m.desk.title
    ? m.talk.say("clinch-title", [`And that should do it! ${city} is going to win the championship!`, `${city} can run out the clock! They're going to be champions!`])
    : m.talk.say("clinch", [`And that should do it. ${city} can run out the clock.`, `That just about wraps it up for ${city}.`, `And ${city} can start to celebrate.`]);
}

/** The clock, when it matters: as it passes one of those, and every few plays at the end of a half. `said` is what has been called ("4:120"), `since` the plays since the last. */
export function clockCall(m: Moment, said: Set<string>, since: number): string {
  if (m.period > 4 || !m.downs || m.info.situation.startsWith("2-point")) return "";
  const t = m.talk;
  const s = m.clock;
  const near = Math.abs(m.lead) <= 16;
  // The last play there'll be.
  if (m.period === 4 && s <= 10 && m.lead <= 0 && m.lead >= -8 && !said.has("last")) {
    said.add("last");
    const city = m.offense.city;
    return m.lead < -3 ? t.say("last-play", [`Time for one more. ${city} has to get to the end zone.`, `One play left, and ${city} needs a touchdown.`]) : `Time for one more, and ${city} needs points.`;
  }
  const passed = (CLOCKS[m.period] ?? []).filter((x) => s <= x && (near || m.period !== 4 || x === 120));
  const mark = passed.at(-1);
  const fresh = mark !== undefined && s > mark * 0.55 && !said.has(`${m.period}:${mark}`);
  for (const x of passed) said.add(`${m.period}:${x}`);
  const hurry = m.twoMinute && near && m.lead <= 0 && since >= LOOK;
  if (!fresh && !hurry) return "";
  const where = m.period === 4 ? t.say("clock-game", ["to go", "left in the game", "to play"]) : m.period === 2 ? t.say("clock-half", ["left in the half", "until halftime", "to go in the half"]) : `left in the ${quarter(m.period)} quarter`;
  const minutes = Math.round(s / 60);
  const exact = `${Math.floor(s / 60)}:${String(Math.floor(s % 60)).padStart(2, "0")}`;
  const time = s < 60 ? `${round(s)} seconds` : fresh && Math.abs(s - minutes * 60) <= 4 ? some(minutes, "minute") : s < 120 || (hurry && !fresh) ? exact : t.say("clock-how", [exact, s < minutes * 60 && `Just under ${some(minutes, "minute")}`, s > minutes * 60 && `Just over ${some(minutes, "minute")}`]);
  const mine = m.info.timeouts[m.o];
  const outs = mine ? `${some(mine, "timeout")}` : "no timeouts";
  const far = Math.ceil(-m.lead / 8);
  const title = m.desk.title && m.period === 4 && fresh && mark! >= 120 && mark! <= 240 && Math.abs(m.lead) <= 8;
  const need = title ? "with a championship on the line" : m.period !== 4 || !fresh ? "" : m.lead === 0 ? "and it's tied" : m.lead < 0 && m.lead >= -3 ? `and they're down ${m.lead === -1 ? "one" : count(-m.lead)}` : m.lead < -3 && m.lead >= -7 ? "and they need a touchdown" : m.lead === -8 ? "and they need a touchdown and two" : m.lead < -8 && far <= 3 ? `and they need ${count(far)} scores` : "";
  return `${upper(time)} ${where}${t.say(title ? "clock-title" : "clock-with", [!title && ".", !title && m.twoMinute && m.lead <= 0 && `, ${outs} for ${m.offense.city}.`, need && `, ${need}.`])}`;
}

function fieldGoal(m: Moment, kicker: Man | null): Beat {
  const t = m.talk;
  const d = m.downs;
  const long = d ? 100 - d.yard + 17 : 0;
  const who = kicker?.last ?? "The kicker";
  const tried = kicker ? m.statWas(kicker.id, "fg_attempts") : 0;
  const missed = tried - (kicker ? m.statWas(kicker.id, "fg_made") : 0);
  const stake = !m.late || Math.abs(m.lead) > 3 ? "" : m.lead === 0 ? "For the lead." : m.lead === -3 ? "To tie it." : m.lead < 0 ? "For the lead!" : "";
  const text = stake
    ? `${kicker?.name ?? who}, from ${long}. ${stake}`
    : t.say("fg-set", [`${who}, from ${long}.`, `${who} will try it from ${long}.`, long >= 50 && `This is a long one. ${long} yards, for ${who}.`, missed > 0 && missed === tried && `${who} has already missed ${count(missed)}. This is from ${long}.`, long <= 30 && `Chip shot for ${who}.`, long <= 30 && `This ought to be easy for ${who}. ${long} yards.`, `${who} comes out. It's ${long} yards.`, `A ${long}-yard try, for ${who}.`.replace(/^A (8|11|18)/, "An $1")]);
  return { tick: -PRE_SNAP, text, energy: stake ? 0.7 : 0.25, pri: 2, late: 2 };
}

// ---- The play ----

/** His call of the play, and what he adds when it has sunk in. */
export function script(m: Moment, heat: Heat): { beats: Beat[]; after: string; energy: number } {
  const all = told(m, heat);
  all.beats.sort((a, z) => a.tick - z.tick);
  // What he starts, he has the time to say: with less of the names, down to just the one if need be.
  const star = m.man(m.result?.target ?? m.result?.carrier);
  const settle = (b: Beat, text: string) => {
    b.text = text;
    if (b.or) b.or = m.names.fill(b.or, m.setting, 1);
    m.names.note(text, m.setting);
    return true;
  };
  all.beats = all.beats.filter((b, k) => {
    const next = all.beats[k + 1];
    const fill = (text: string, most: Form) => m.names.fill(text, m.setting, most);
    // A shout has no time for a man's position.
    if (!next || next.pri < b.pri || b.pri === 3) return settle(b, fill(b.text, b.energy >= SHOUT || b.pri === 3 ? 1 : 2));
    for (const text of star && !b.spare ? [b.text, `${star.last}...`] : [b.text])
      for (const most of [2, 1, 0] as const) {
        const full = fill(text, most);
        if ((0.9 * spokenFor(full)) * HZ <= next.tick - b.tick) return settle(b, full);
      }
    return false;
  });
  return all;
}

function told(m: Moment, heat: Heat): { beats: Beat[]; after: string; energy: number } {
  const beats: Beat[] = [];
  const r = m.result;
  const rec = m.rec;
  const none = { beats, after: "", energy: 0 };
  if (!r || !rec) return none;
  const t = m.talk;
  const end = r.ticks;
  const say = (tick: number, text: string, energy: number, pri: Beat["pri"], late = 0.7, spare = false) => {
    if (text) beats.push({ tick: Math.round(tick), text, energy, pri, late, spare });
  };
  /** What he says instead, if the man who did it hasn't been named on the play. */
  const unless = (of: Man | null, or: string) => {
    const b = beats.at(-1);
    if (b && of) Object.assign(b, { of, or });
  };
  /** A sentence begun no sooner than `from`, and in time to finish just after `by`. */
  const landing = (from: number, by: number, text: string, energy: number, pri: Beat["pri"]) => {
    // New faces get as much of their names as there's time for, and a little more.
    const lasts = (full: string) => HZ * (0.8 * spokenFor(full) - 0.35);
    const full = ([2, 1, 0] as const).map((most) => m.names.fill(text, m.setting, most)).find((x, k) => k === 2 || from + lasts(x) <= by + 2 * HZ)!;
    say(Math.max(from, by - lasts(full)), full, energy, pri, 0.8);
  };

  if (r.kind === "Kneel") return t.chance(0.5) ? { beats: [{ tick: 12, text: t.say("kneel", [`And he'll kneel on it.`, `He takes a knee.`]), energy: 0.05, pri: 0, late: 1 }], after: "", energy: 0 } : none;
  if (r.kind === "Spike") return { beats: [{ tick: 10, text: t.say("spike", [`Spikes it. Clock stops.`, `He kills the clock.`]), energy: 0.35, pri: 1, late: 1 }], after: "", energy: 0 };
  if (r.kick) return kick(m, heat);

  const two = m.info.situation.startsWith("2-point");
  const scored = r.outcome === "Touchdown" || r.defensive_td;
  const handoff = m.last("Keep") ?? m.last("Handoff") ?? m.last("Pitch");
  const thrown = m.last("Throw");
  const caught = m.last("Catch");
  const first = handoff ? handoff.tick : thrown ? thrown.tick : 20;
  const big = heat >= 2;
  const Q = m.nm(m.passer);
  const runner = m.man(r.carrier);
  /** The quarterback has it, and everybody waits: his name, if there's time for it before `by`. */
  const waiting = (by: number): boolean => {
    if (by < 46 || m.trick || !t.chance(big ? 0.5 : 0.36)) return false;
    const long = by > 2.5 * HZ;
    const at = long && t.chance(0.5) ? Math.min(by - 42, 1.3 * HZ) : 15;
    say(at, t.say("hold", [`${Q}...`, `${Q}, back to throw...`, `${Q} drops back...`, `${Q}, looking...`, `Here's ${Q}...`, long && `${Q} has time...`, long && `${Q}, still looking...`, long && `Good protection for ${Q}...`]), 0.3, big ? 1 : 0, 0.3, true);
    return true;
  };
  /** The tackles he gets out of, as he does. */
  const moves = (from: number) => {
    let last = from;
    for (const e of m.broken) {
      if (e.tick - last < 26 || end - e.tick < 14) continue;
      last = e.tick;
      say(e.tick, move(m, e), big ? 0.75 : 0.5, big ? 2 : 1, 0.4, true);
    }
  };
  const loose = m.broken.length > 0 && !scored && r.yards >= 3;

  // ---- What it pretends to be ----
  if (m.trick === "flea") {
    const give = m.last("Handoff");
    const pitch = m.last("Pitch");
    if (pitch) say(pitch.tick, t.say("flea", [`Flea flicker!`, `It's a flea flicker!`, `They pitch it BACK! Flea flicker!`]), 0.85, 3, 0.6);
    else if (give) say(give.tick, `${m.nm(m.man(give.to))}...`, 0.3, 1);
  } else if (m.trick === "hb" && thrown) {
    const give = m.last("Pitch") ?? m.last("Handoff");
    if (give) say(give.tick, `${t.say("hb-toss", ["Toss to", "Pitch to"])} ${m.nm(m.man(give.to))}...`, 0.35, 1);
    say(Math.max((give?.tick ?? 0) + 26, thrown.tick - 24), t.say("hb-pass", [`He's going to THROW it!`, `Wait a minute, he's THROWING it!`, `Halfback pass!`]), 0.9, 3, 0.6);
  }

  // ---- How it starts ----
  if (r.kind === "Run" && !r.scramble) {
    if (heat <= 1 && !two && !loose) {
      landing(first, end, ground(m), heat ? 0.35 : 0.15, heat ? 1 : 0);
      return { beats, after: "", energy: 0 };
    }
    say(first, opener(m), 0.35, 1);
    moves(first + 12);
    if (heat <= 1 && !two) {
      const got = `${gain(m)}${chains(m)}`;
      say(end, upper(got), 0.4, 1, 1);
      unless(runner, `${runner?.last}, ${got}`);
      return { beats, after: "", energy: 0 };
    }
  } else if (r.outcome === "Sack") {
    const sack = m.last("Sack");
    const press = m.last("Pressure");
    const at = sack?.tick ?? end;
    waiting(Math.min(at, press?.tick ?? at));
    if (press && at - press.tick > 24) say(press.tick, t.say("pressure", [`Pressure...`, `Here comes ${m.nm(m.man(press.by))}...`, `He's in trouble...`, `Pocket's collapsing...`]), 0.55, 2, 0.4);
    const by = m.man(sack?.by);
    const who = by?.last ?? "the rush";
    const qb = m.nm(m.man(m.last("Sack")?.passer ?? r.carrier ?? 5));
    if (!m.has("Fumble") && r.outcome === "Sack")
      say(at, t.say("sack", [`Down he goes! ${upper(who)}!`, `${upper(who)} got him!`, `Sacked! ${upper(who)}!`, `And ${who} swallows him up!`, `${qb} never had a chance! ${upper(who)}!`, `Oh, and he's buried by ${who}!`, `Got him! It's ${who}!`, `${upper(who)} is there! Sack!`, `Nowhere to go! ${upper(who)}!`]), m.late ? 0.95 : 0.8, 3, 1.5), unless(m.man(5), t.say("sack-who", [`${upper(who)} sacks ${qb}!`, `${qb} goes down! ${upper(who)}!`, `${upper(who)} gets to ${qb}!`, `${upper(who)} drops ${qb}!`, `${qb} is down! ${upper(who)} got there!`, `They get to ${qb}! It's ${who}!`, `${upper(who)} brings ${qb} down!`, `No time for ${qb}! ${upper(who)}!`]));
    if (m.book.recent(m.o, 2).find((x) => x.index < m.info.index)?.outcome === "Sack" && beats.length) Object.assign(beats.at(-1)!, { text: t.say("sack-again", [`Again! It's ${who} this time!`, `And down he goes again! ${upper(who)}!`]), or: t.say("sack-again-who", [`Again! ${qb} goes down again! It's ${who}!`, `They get ${qb} again! ${upper(who)}, this time!`]) });
  } else {
    // He ran around, and then he threw it: that's a pass.
    const run = r.scramble || !thrown ? m.last("Scramble") : undefined;
    if (run) {
      waiting(run.tick);
      if (heat <= 1) {
        landing(run.tick, end, scramble(m), 0.45, 1);
        return { beats, after: "", energy: 0 };
      }
      say(run.tick, t.say("scramble", [`${m.nm(m.man(5))} takes off!`, `He's going to run for it!`, `Tucks it, and he's off!`]), 0.6, 2);
      moves(run.tick + 20);
    } else if (r.throwaway) {
      waiting(end - 10);
      say((m.last("ThrowAway") ?? { tick: end }).tick, t.say("away", [`Nothing there. He throws it away.`, `And he'll just get rid of it.`, `${m.nm(m.man(5))} throws it out of bounds, and smartly.`, `${m.nm(m.man(5))} looks, looks, and throws it away.`, `Nobody open, and he throws it away.`]), 0.2, 1);
      if (!two) return { beats, after: "", energy: 0 };
    } else if (thrown) {
      if (heat <= 1 && !two) {
        const held = waiting(thrown.tick);
        if (loose && caught) {
          say(thrown.tick, `${target(m, held)}...`, 0.3, 1);
          moves(Math.max(caught.tick, thrown.tick + 24));
          const got = `${gain(m)}${chains(m)}`;
          say(end, upper(got), 0.4, 1, 1);
          unless(runner, `${runner?.last}, ${got}`);
        } else landing(thrown.tick, caught ? Math.min(end, caught.tick + 45) : end, air(m, held), heat ? 0.35 : 0.18, heat || held ? 1 : 0);
        return { beats, after: "", energy: 0 };
      }
      const held = waiting(thrown.tick);
      const to = m.man(thrown.target);
      const deep = Number(thrown.x) - m.info.los_x;
      const zone = Number(thrown.x) >= GOAL_X + 1;
      say(
        thrown.tick,
        deep >= 28
          ? t.say("bomb", [`Going up top! ${m.nm(to)}!`, `He's letting it fly! ${m.nm(to)} is down there!`, `Deep ball... ${m.nm(to)}...`, `Launches it, for ${m.nm(to)}!`, !held && `${Q}, all the way downfield...`])
          : zone
            ? t.say("zone", [`End zone...`, `To the end zone, ${m.nm(to)}...`, `Looking for ${m.nm(to)}...`, `Fires, end zone...`])
            : deep >= 14
              ? t.say("shot", [!held && `${Q}, over the middle... ${m.nm(to)}...`, `Downfield for ${m.nm(to)}...`, `Steps up, throws... ${m.nm(to)}...`, `${m.nm(to)}, down the field...`])
              : t.say("toss", [!held && `${Q} to ${m.nm(to)}...`, `Out to ${m.nm(to)}...`, caught ? `${m.nm(to)} has it...` : `${m.nm(to)}...`, `Quick throw, ${m.nm(to)}...`]),
        deep >= 28 ? 0.75 : 0.45,
        2,
        0.5,
      );
      const over = r.outcome === "Interception" || r.outcome === "Incomplete";
      const other = caught && !over && caught.player !== r.target ? m.man(caught.player) : undefined;
      if (caught && other) say(caught.tick, t.say("tipped", [`It's TIPPED, and ${other.last} comes down with it!`, `Off a man's hands, and ${other.last} has it! Are you kidding me?`]), 1, 3, 2);
      else if (caught && !over && deep >= 12 && !(scored && end - caught.tick < 20))
        say(caught.tick, caught.contested ? t.say("contested", [`Goes up and gets it!`, `What a catch!`, `In traffic, and he's got it!`, `He came down with it! How about that!`]) : deep >= 25 ? t.say("deep-catch", [`He's got it!`, `Caught!`, `Right in stride!`, `Oh, what a throw!`, `On the money!`, `And he runs under it!`]) : t.say("catch", [`Got it!`, `Complete!`, `Makes the grab!`, `Hauls it in!`, `And it's caught!`, `He has it!`, `Pulls it in!`]), deep >= 25 || caught.contested ? 0.9 : 0.6, 2, 0.6);
      if (caught && !over) moves(caught.tick + 20);
    }
  }

  // ---- How it ends ----
  const fumble = m.last("Fumble");
  if (fumble) {
    say(fumble.tick, t.say("fumble", [`Ball's out! Ball's out!`, `He lost it! It's on the ground!`, `FUMBLE!`, `It's loose! Who's got it?`]), 1, 3, 2);
    const loser = m.man(fumble.carrier);
    unless(loser, t.say("fumble-who", [`${loser?.last} lost it! It's on the ground!`, `FUMBLE! ${loser?.last}!`, `It's loose! ${loser?.last} put it on the ground!`]));
    const rec2 = m.last("Recovery");
    // (After an interception it's anybody's guess whose it was.)
    const pick0 = m.has("Interception");
    if (rec2) {
      const team = m.side(m.teamOf(rec2.player));
      say(rec2.tick, team === m.offense && !pick0 ? t.say("recovery-own", [`${team.city} falls on it! They keep it!`, `And ${team.city} gets it back!`, `${m.nm(m.man(rec2.player))} saves it, for ${team.city}!`]) : t.say("recovery", [`${team.city} has it!`, `And it's ${team.city}'s football!`, `${m.nm(m.man(rec2.player))} is on it, for ${team.city}!`]), 0.9, 3, 4);
    }
  }
  const pick = m.last("Interception");
  if (pick) {
    const by = m.man(pick.player);
    say(pick.tick, t.say("int", [`INTERCEPTED! ${by?.name ?? "The defense"}!`, `It's picked! ${by?.name ?? "The defense"} has it!`, `Oh no. Right to ${by?.name ?? "the defense"}!`, `And that is PICKED OFF! ${by?.name ?? "The defense"}!`, `${by?.last ?? "The defense"} took it away!`]), 1, 3, 3);
  }
  const blocked = m.last("Blocked");
  if (blocked) say(blocked.tick, t.say("blocked", [`It's BLOCKED!`, `BLOCKED! ${m.nm(m.man(blocked.by))} got it!`]), 1, 3, 2.5);
  if (two) {
    say(end, rec.score[m.o] > rec.before[m.o] ? t.say("two-good", [`They got it! Two points!`, `They're in! That's two!`]) : t.say("two-bad", [`No! They stop it!`, `And it's no good!`]), 0.85, 3, 2);
    if (rec.score[m.o] > rec.before[m.o]) unless(runner, t.say("two-who", [`${runner?.last} is in! Two points!`, `${runner?.last} got it! That's two!`]));
    return { beats, after: "", energy: 0 };
  }
  const td = m.last("Touchdown");
  if (scored || td) {
    const side = m.side(rec.score[0] > rec.before[0] ? 0 : 1);
    const who = m.man((td ?? m.last("Catch"))?.carrier ?? r.carrier);
    const close = m.late || Math.abs(rec.score[0] - rec.score[1]) <= 8;
    const k = m.side(0) === side ? 0 : 1;
    const turn = m.period >= 4 ? swung(rec.before[k] - rec.before[1 - k], rec.score[k] - rec.score[1 - k]) : "";
    const news = turn === "lead" ? ` And ${side.city} has the lead!` : turn === "tie" ? ` And it's all tied up!` : "";
    // His name comes once: here, unless it was in the call.
    say((td ?? { tick: end }).tick, t.say("td", [`TOUCHDOWN, ${side.city.toUpperCase()}!`, `He's in! TOUCHDOWN!`, `Touchdown, ${side.nick}!`, r.kind === "Run" && m.broken.length ? `And he will not be denied! TOUCHDOWN!` : `And he will score! TOUCHDOWN!`, `That's SIX!`, `Into the end zone! TOUCHDOWN!`, `TOUCHDOWN! ${side.nick}!`, `TOUCHDOWN! And listen to ${side === m.side(0) && !m.desk.title ? "this place" : "that sideline"}!`]) + news, close ? 1 : 0.85, 3, 4);
    unless(who, t.say("td-name", [`TOUCHDOWN! ${who?.last}!`, `${who?.last}! TOUCHDOWN!`, `It's ${who?.last}! TOUCHDOWN, ${side.city.toUpperCase()}!`, `${who?.last} is in! TOUCHDOWN!`]) + news);
    return { beats, after: touchdown(m, news !== ""), energy: 0.55 };
  }
  if (r.outcome === "Safety") {
    say(end, t.say("safety", [`Down in the end zone! It's a SAFETY! Two points for ${m.defense.city}!`, `They got him! SAFETY! Two for ${m.defense.city}!`]), 1, 3, 3);
    const down = m.man(r.carrier ?? 5);
    unless(down, `${down?.last} is down in the end zone! It's a SAFETY for ${m.defense.city}!`);
    return { beats, after: `Two points for ${m.defense.city}, and they get the ball back.`, energy: 0.5 };
  }
  if (pick || r.outcome === "FumbleLost") {
    const own = m.endYard(m.d);
    // Whose ball it is has been said, if somebody fell on it.
    const known = fumble && m.last("Recovery");
    return { beats, after: own >= 55 ? t.say("turnover-far", [`And what field position for ${m.defense.city}.`, `${m.defense.city} is already in range.`]) : known ? "" : t.say("turnover", [`${m.defense.city} ball.`, `${m.defense.city} takes it away.`, `And just like that, ${m.defense.city} has it back.`]), energy: 0.5 };
  }

  const d = m.downs;
  const n = round(r.yards);
  const made = rec.converted;
  const stopper = n > 0 && m.tackler && m.teamOf(m.last("Tackle")?.tackler) === m.d ? m.nm(m.tackler) : "";
  if (r.outcome === "Sack") return { beats, after: n <= -9 || d?.down === 3 ? t.say("sack-after", [`That's a loss of ${-n}.`, d?.down === 3 && `And that'll do it for the drive.`, d?.down === 3 && `Here comes the punt team.`]) : "", energy: 0.3 };
  if (d?.down === 4) {
    say(end, made ? t.say("went", [`He got it! First down!`, `They got it!`, `Moves the chains on 4th down!`, `And he's got enough!`]) : t.say("downs", [`He's short! ${m.defense.city} ball!`, `Stopped! They turn it over on downs!`, `No! ${m.defense.city} holds!`, `And the defense stands up!`]), m.late ? 1 : 0.85, 3, 2);
    if (made) unless(runner, t.say("went-who", [`${runner?.last} got it! First down!`, `${runner?.last} has enough! They move the chains!`, `${runner?.last} gets there! First down!`]));
    return { beats, after: "", energy: 0 };
  }
  if (r.outcome === "Incomplete") say(end, missed(m), m.has("Drop") ? 0.7 : 0.45, 2, 1.5), unless(m.man(r.target), `For ${m.nm(m.man(r.target))}, ${missed(m, true)}`);
  else if (n >= 17) {
    const by = m.tackler;
    const on = by && m.teamOf(m.last("Tackle")?.tackler) === m.d ? m.nm(by) : "";
    const spot = reached(m);
    const far = spot && !/around|near/.test(spot) && spot;
    say(end, t.say("big", [`Finally brought down${on ? ` by ${on}` : ""}! ${yards(n)}!`, far && `All the way ${far}!`, spot && `And he takes it ${spot}!`, on && spot && `${on} finally gets him, ${spot}!`, `That's ${n} yards!`, `A gain of ${n}!`, `${n} yards on the play!`, `That's a big one! ${n}!`, `They get ${n} out of it!`, on && `${on} finally runs him down, after ${n}!`, `${on ? `${on} saves a touchdown, maybe. ` : ""}${upper(yards(n))}.`, `Big play for ${m.offense.city}! ${n} yards!`, n >= 30 && `${n} yards, on one snap!`]), Math.min(0.9, 0.5 + n / 90), 2, 2.2);
    unless(runner, t.say("big-who", [`Big play for ${runner?.last}! ${n} yards!`, far && `${runner?.last}, all the way ${far}!`, spot && !far && `${runner?.last} gets it ${spot}!`, `${n} yards for ${runner?.last}!`, `What a play by ${runner?.last}! ${n} yards!`, `${runner?.last} picks up ${n}!`]));
  } else if (d?.down === 3) say(end, made ? t.say("conv", [`And he's got the first down!`, `First down!`, `That'll move the chains!`, reached(m) && `First down, ${reached(m)}!`]) : t.say("stop", [`And he's short!`, `They got the stop!`, `Not enough!`, stopper && `${stopper} makes the stop!`, stopper && `Short! ${stopper} gets him down!`]), 0.65, 2, 1.5);
  else if (m.has("Fumble")) m.last("Recovery") || say(end, t.say("kept", [`They keep it, somehow.`, `${m.offense.city} gets it back.`]), 0.45, 2, 2);
  else {
    const got = `${gain(m)}${chains(m)}`;
    say(end, upper(got), 0.5, 2, 1.5);
    unless(runner, `${runner?.last}, ${got}`);
  }
  return { beats, after: "", energy: 0 };
}

/** What kind of run it is, for a man who can tell. */
function runKind(play: string): string {
  return /Counter/.test(play) ? "counter" : /Draw/.test(play) ? "draw" : /Jet/.test(play) ? "jet" : /Sweep/.test(play) ? "sweep" : /Toss|Pitch/.test(play) ? "toss" : /Trap/.test(play) ? "trap" : /Dive|Sneak/.test(play) ? "dive" : /Outside|Wide|Stretch/.test(play) ? "outside" : /Power|Duo|Iso|Pin/.test(play) ? "power" : "";
}

function opener(m: Moment): string {
  const t = m.talk;
  const keep = m.last("Keep");
  const who = m.nm(m.man(m.result?.carrier ?? m.last("Handoff")?.to));
  if (keep) return t.say("keep", [`${who} keeps it`, `${who} pulls it`, `Fake, and ${who} keeps`]) + "...";
  const kind = runKind(m.info.play);
  const last = m.book.recent(m.o, 2).find((x) => x.index < m.info.index);
  const him = m.man(m.result?.carrier);
  if (him?.group === "QB") return t.say("qb-run", [`${who} keeps it himself`, `${who} on the designed run`, `${who}, on the keeper`]) + "...";
  const again = !!him && m.names.known(him) && last?.kind === "Run" && last.text.includes(`{${m.man(m.result?.carrier)?.id}}`);
  return (
    t.say("run-open", [
      `${who}`,
      `${who}`,
      `Here's ${who}`,
      `Give to ${who}`,
      again && `${who} again`,
      again && `Right back to ${who}`,
      `Handed to ${who}`,
      `${who} gets the call`,
      `They give it to ${who}`,
      kind === "counter" && `Counter, ${who}`,
      kind === "draw" && `It's a draw, ${who}`,
      kind === "sweep" && `Sweep, ${who}`,
      kind === "jet" && `Jet sweep, ${who}`,
      kind === "jet" && `${who} on the jet sweep`,
      kind === "jet" && `Motion, and they hand it to ${who}`,
      kind === "toss" && `Toss to ${who}`,
      kind === "trap" && `${who} on the trap`,
      kind === "dive" && `${who}, straight ahead`,
      kind === "outside" && `${who}, trying the edge`,
      kind === "power" && `${who}, following ${/Power|Pin/.test(m.info.play) ? "the pulling guard" : "his blockers"}`,
      kind === "" && `${who}, inside`,
    ]) + "..."
  );
}

/** Getting out of a tackle, in the time it takes. */
function move(m: Moment, e: PlayEvent): string {
  const t = m.talk;
  if (e.result === "broke free") return t.say("free", [`Breaks free!`, `Still on his feet!`, `Won't go down!`]);
  switch (e.mv) {
    case "juke":
      return t.say("juke", [`Makes him miss!`, `Shakes him!`, `Jukes one!`, `Oh, what a move!`]);
    case "spin":
      return t.say("spin", [`Spins out of it!`, `Spins free!`]);
    case "stiff-arm":
      return t.say("stiff", [`Stiff-arm!`, `Throws out the stiff-arm!`]);
    case "truck":
      return t.say("truck", [`Runs him over!`, `Lowers the shoulder!`, `Right through him!`]);
    case "hurdle":
      return t.say("hurdle", [`Hurdles him!`, `Goes right over the top!`]);
    default:
      return t.say("through", [`Breaks a tackle!`, `Runs through it!`, `Slips one!`]);
  }
}

/** The place on the field he got to, when it's one that people would look up for ("across midfield"), or "". */
function reached(m: Moment): string {
  const from = m.downs?.yard;
  if (from === undefined || m.result?.outcome === "Touchdown") return "";
  const t = m.talk;
  const to = Math.min(99, round(m.endYard(m.o)));
  const n = to - from;
  if (n < 4) return "";
  if (from < 90 && to >= 90) return to >= 96 ? `down to the ${100 - to}` : t.say("at-10", ["down inside the 10", `down to the ${100 - to}`]);
  if (from < 80 && to >= 80) return t.say("at-20", ["down inside the 20", "into the red zone"]);
  if (from < 50 && to >= 50) return to <= 53 ? "out to midfield" : to < 60 ? "across midfield" : `down to the ${100 - to}`;
  if (from < 42 && to >= 46) return "out near midfield";
  if (from <= 5 && to >= 11) return "out of the shadow of their own goalposts";
  const ten = Math.round(to / 10) * 10;
  if (Math.abs(to - ten) > 1 || n < 6 || ten < 20 || ten > 70) return "";
  return ten < 50 ? `out around the ${ten}` : `down around the ${100 - ten}`;
}

/** What he got, as the end of a sentence: the yards, the place, who stopped him, or how he got the last of it. */
function gain(m: Moment): string {
  const t = m.talk;
  const r = m.result!;
  const n = round(r.yards);
  const by = m.tackler && m.teamOf(m.last("Tackle")?.tackler) === m.d ? m.nm(m.tackler) : "";
  const extra = r.contact_x === null ? 0 : r.yards - Math.max(0, r.contact_x);
  const forward = extra >= 2.2 && !m.broken.length && n >= 3;
  const crowd = m.last("Duel")?.result === "gang";
  const spot = reached(m);
  const made = m.rec!.converted;
  // Ten yards on 1st and 10 that isn't a first down.
  if (!made && m.downs && n >= Math.round(m.downs.distance)) return m.downs.goal ? t.say("gain-goal", [`and he's down just short of the goal line`, `inches away`]) : t.say("gain-shy", [`and he's just short of the sticks`, `a yard short of the first`, by && `${by} gets him just short`]);
  if (r.outcome === "OutOfBounds" && n > 2) return t.say("gain-out", [`out of bounds after ${n}`, `steps out with ${n}`, spot && `runs out of bounds, ${spot}`]);
  if (n <= 3) return t.say("gain-short", [n === 1 ? `maybe a yard` : `for ${n}`, n > 1 && !made && `gets a couple`, made && `falls forward`, made && n > 1 && `picks up the ${n}`, !made && by && `and ${by} closes it down`, by && `${by} wraps him up`, !made && `not much there`, crowd && `and three of them bring him down`]);
  return t.say(n <= 7 ? "gain-ok" : "gain-good", [
    `for ${n}`,
    `picks up ${n}`,
    by && `${n} before ${by} gets him down`,
    by && `${by} makes the tackle after ${n}`,
    spot && `${spot}`,
    spot && `gets it ${spot}`,
    forward && `falls forward for ${n}`,
    forward && `keeps the legs going, gets ${n}`,
    forward && `drags a man for the last of it`,
    crowd && `it takes a whole crowd to get him down`,
    n > 7 && `a nice gain of ${n}`,
    `and that's ${n}`,
    `gets ${n} out of it`,
    `good for ${n}`,
    by && `${by} there to stop it, after ${n}`,
    n > 7 && `chews up ${n}`,
  ]);
}
/** The end of it, if it moved the chains. */
const chains = (m: Moment): string => (m.rec!.converted ? m.talk.say("first", [`. First down.`, `, and a first down.`, `, and the chains move.`, `. That'll be a first down.`, `. ${m.offense.city} first down.`, `. Fresh set of downs.`, `, and that's enough for a first down.`, `, past the sticks.`, `. New set of downs.`, `. And they keep it going.`]) : ".");

/** A routine run in one breath. */
function ground(m: Moment): string {
  const t = m.talk;
  const r = m.result!;
  const n = round(r.yards);
  const by = m.tackler && m.teamOf(m.last("Tackle")?.tackler) === m.d ? m.nm(m.tackler) : "";
  const made = m.rec!.converted;
  const end = made && n <= 3
    ? gain(m)
    : n < 0
      ? t.say("run-loss", [by && `and ${by} was waiting for him`, by && `and ${by} gets him in the backfield`, `and that's going the wrong way`, by && `dropped by ${by}`, `loses ${-n}`])
      : n <= 1
        ? t.say("run-none", [`nothing doing`, `and that goes nowhere`, by && `${by} is right there`, `stacked up`, by && `and ${by} says no`, `into a wall`, `maybe a yard`])
        : t.chance(0.25) && n >= 4
          ? t.say("run-ok", [`a good, tough ${n} yards`, `finds a little crease`, !made && `and that'll do`, m.downs?.down === 1 && `right on schedule`, n > 7 && `big hole, gets ${n}`, n > 7 && `and there's some room, ${n} yards`])
          : gain(m);
  return `${opener(m).slice(0, -3)}, ${end}${chains(m)}`;
}

function scramble(m: Moment): string {
  const t = m.talk;
  const qb = m.nm(m.man(5));
  const n = round(m.result!.yards);
  return t.say("scr-short", [n > 0 ? `${qb} takes off, gets ${n}.` : `${qb} tries to run, and no.`, n > 0 ? `${qb} pulls it down, and he'll take the ${n}.` : `${qb} has nowhere to go.`, n > 3 ? `${qb} on the move, ${n} yards.` : `Flushed out, and ${qb} gets what he can.`]) + (m.rec!.converted ? t.say("scr-first", [` First down.`, ` And he's past the sticks.`]) : "");
}

/** Who it's thrown to, as it leaves; `held`: everybody has just heard who's throwing it. */
function target(m: Moment, held: boolean): string {
  const t = m.talk;
  const r = m.result!;
  const qb = m.nm(m.man(5));
  const to = m.nm(m.man(r.target ?? m.last("Throw")?.target));
  const screen = /Screen/.test(m.info.play);
  const far = (r.air_yards ?? Number(m.last("Throw")?.x ?? 0) - m.info.los_x) >= 12;
  return t.say("pass-open", [
    !held && `${qb} to ${to}`,
    !held && `${qb}, to ${to}`,
    `${to}`,
    `Throws for ${to}`,
    held && `Finds ${to}`,
    held && `Fires to ${to}`,
    held && `Over to ${to}`,
    screen && `Screen, ${to}`,
    screen && `They set up the screen for ${to}`,
    screen && `Swings it out to ${to}`,
    screen && `Little screen to ${to}`,
    !far && !screen && `Underneath, ${to}`,
    !far && `Quick one to ${to}`,
    far && !held && `${qb}, down the field for ${to}`,
    far && `Looking for ${to}`,
    `Out to ${to}`,
    `Ball's out, ${to}`,
    `That's for ${to}`,
    !held && `${qb} goes to ${to}`,
    !held && `${qb} looks for ${to}`,
    !far && !screen && `Short one, ${to}`,
    far && `Down the field, ${to}`,
  ]);
}

/** A routine pass in one breath: the throw as it leaves, the rest as it gets there. */
function air(m: Moment, held: boolean): string {
  const t = m.talk;
  const r = m.result!;
  const open = target(m, held);
  const to = m.nm(m.man(r.target ?? m.last("Throw")?.target));
  if (r.outcome === "Incomplete") return `${open.replace(/^Finds/, "Throws for")}, ${missed(m, true)}`;
  const n = round(r.yards);
  const by = m.tackler && m.teamOf(m.last("Tackle")?.tackler) === m.d ? m.nm(m.tackler) : "";
  const end =
    n <= 0
      ? t.say("pass-none", [`and it goes nowhere`, by && `and ${by} is all over it`, `for nothing`, by && `${by} blows it up`])
      : n <= 4
        ? t.say("pass-short", [`for ${n === 1 ? "a yard" : n}`, `a short gain`, by && `and ${by} is right there`, by && `${by} makes the tackle right away`, n >= 3 ? `gets a few` : `gets a couple`, `just a dump-off`])
        : t.chance(0.25)
          ? t.say("pass-ok", [`good for ${n}`, `easy pitch and catch, ${n}`, n > 9 && `and he's got ${n}`, n > 9 && `and that's a good one, ${n}`])
          : gain(m);
  // It's the receiver who got it, whoever the sentence began with.
  const his = open.endsWith(to) && open !== to && /^(picks|gets|keeps|falls|drags|chews|steps|runs|finds)\b/.test(end) ? "who " : "";
  return `${open}, ${his}${end}${chains(m)}`;
}

/** Why it wasn't caught; `mid` in the middle of a sentence. */
function missed(m: Moment, mid = false): string {
  const t = m.talk;
  const r = m.result!;
  const to = m.nm(m.man(r.target));
  const last = [...m.events].reverse().find((e: PlayEvent) => ["Drop", "Breakup", "PunchOut", "Batted", "KnockedLoose", "CaughtOutOfBounds"].includes(e.type));
  const by = m.nm(m.man(last?.player ?? last?.by));
  const placed = String(m.last("Throw")?.placement ?? "");
  const text =
    last?.type === "Drop"
      ? t.say("drop", [`and he DROPPED it!`, `right through his hands!`, `and he couldn't hang on!`, `it's dropped!`])
      : last?.type === "Batted"
        ? t.say("batted", [`batted down by ${by}`, `and ${by} swats it at the line`])
        : last?.type === "CaughtOutOfBounds"
          ? t.say("oob", [`caught, but he's out of bounds`, `no, he couldn't keep his feet in`])
          : last
            ? t.say("breakup", [`broken up by ${by}`, `and ${by} knocks it away`, `${by} got a hand in there`, `no, ${by} was all over him`, `and ${by} says no`])
            : placed === "overthrown" || placed === "high"
              ? t.say("over", [`and it sails on him`, `and it's over his head`, `and that's overthrown`])
              : placed === "underthrown" || placed === "low"
                ? t.say("under", [`in the dirt`, `short of him`, `and it dies on him`])
                : t.say("inc", [`incomplete`, `no good`, `can't connect`, mid ? `and it's not there` : `${to} couldn't get there`, `off the mark`]);
  const full = mid ? text : upper(text);
  return /[.!]$/.test(full) ? full : `${full}.`;
}

/** The scores it takes to make up a lead. */
const needed = (lead: number): number => Math.ceil(Math.abs(lead) / 8);
/** How many it is now, if a score just changed that and the lead didn't change hands; or 0. */
function possessions(was: number, now: number): number {
  return was * now > 0 && needed(was) !== needed(now) ? needed(now) : 0;
}

/** What a score did to the lead: took it, tied it, or neither ("was" and "now" are the scoring side's). */
const swung = (was: number, now: number): "lead" | "tie" | "" => (was <= 0 && now > 0 ? "lead" : was < 0 && now === 0 ? "tie" : "");

/** After the shout: how, and what it does to the game. He's been named, and the score can wait for the kick. `told`: the shout had the lead in it. */
function touchdown(m: Moment, told: boolean): string {
  const t = m.talk;
  const r = m.result!;
  const rec = m.rec!;
  const team = rec.score[0] > rec.before[0] ? 0 : 1;
  const side = m.side(team);
  const who = m.man(r.carrier);
  const qb = m.nm(m.passer);
  const was = rec.before[team] - rec.before[1 - team];
  const now = was + rec.score[team] - rec.before[team];
  const apart = possessions(was, now + (rec.score[team] - rec.before[team] === 6 ? 1 : 0));
  const scores = apart <= 3 ? apart : 0;
  const n = round(r.yards);
  const back = r.defensive_td || r.kick;
  const pass = r.kind === "Pass" && !r.scramble;
  // What it gives him, today and this year.
  const kind = back ? "" : pass ? "receiving_tds" : "rush_tds";
  const today = who && kind ? m.stat(who.id, "receiving_tds") + m.stat(who.id, "rush_tds") : 0;
  const year = who && kind && m.desk.underway && !m.desk.playoffs ? m.season(who.id, kind) : 0;
  const thrown = pass && m.passer ? m.stat(m.passer.id, "pass_tds") : 0;
  const far = n >= 15 ? `${n} yards` : "";
  const how = back
    ? t.say("td-def", [`The defense does it!`, `All the way back!`])
    : t.say("td-more", [
        far && `${upper(far)} on the play.`,
        today === 2 && `He's got two of them today.`,
        today >= 3 && `That's ${count(today)} today. ${upper(count(today))}!`,
        today > 0 && year >= 3 && `That's ${count(year)} touchdown ${pass ? "catches" : "runs"} on the season for him.`,
        thrown >= 2 && `${upper(count(thrown))} touchdown passes now for ${qb}.`,
        pass && thrown < 2 && `And ${qb} put it right there.`,
        !pass && n <= 3 && `From ${some(Math.max(1, n), "yard")} out.`,
        !pass && n > 3 && `From ${n} yards out.`,
        `That's how you finish a drive.`,
        r.yards < 20 && `And they don't settle for three.`,
        `${side.city} gets what it came for.`,
        `And ${side.city} cashes in.`,
        `Seven plays or seventy, they all count the same.`,
      ]);
  const effect = told
    ? ""
    : was < 0 && now > 0
      ? t.say("td-lead", [`And ${side.city} has the lead!`, `${side.city} is in front!`, `We have a new leader.`])
      : now === 0
        ? t.say("td-tie", [`And we are all tied up!`, `All even!`])
        : was === 0
          ? rec.before[0] === 0
            ? t.say("td-first", [`${side.city} strikes first.`, `First blood, ${side.city}.`, `And we have our first points.`])
            : t.say("td-front", [swings(m.book.log.filter((x) => x.index < rec.index)).most[team] > 0 && `${side.city} is back in front.`, `And ${side.city} breaks the tie.`])
          : now > 0
            ? t.say("td-add", [scores >= 2 && `And that makes it a ${scores >= 3 ? "three" : "two"}-possession game.`, scores >= 2 && `So now it's ${scores >= 3 ? "three" : "two"} scores.`, !scores && `${side.city} ${now >= 17 ? "is pouring it on" : "stretches it out"}.`, !scores && `And the lead gets bigger.`])
            : now <= -17 && m.left < 300 ? "" : now === -1 ? t.say("td-kick", [`And the kick would tie it.`, `They're a kick away from being tied.`]) : t.say("td-cut", [scores === 2 && `So that gets it back to two scores.`, scores === 1 && `Back to a one-possession game!`, !scores && `${side.city} is ${now >= -8 ? "right back in this" : rec.before[team] === 0 ? "on the board, at least" : "still swinging"}.`]);
  return `${how} ${effect}`.trim();
}

function kick(m: Moment, heat: Heat): { beats: Beat[]; after: string; energy: number } {
  const t = m.talk;
  const r = m.result!;
  const k = r.kick!;
  const beats: Beat[] = [];
  const say = (tick: number, text: string, energy: number, pri: Beat["pri"], late = 1) => {
    if (text) beats.push({ tick, text, energy, pri, late });
  };
  const out = (after = "", energy = 0.4) => ({ beats, after, energy });
  const rcv = m.side(m.d);
  const good = m.last("FieldGoal");
  const blocked = m.last("Blocked");
  if (blocked) say(blocked.tick, t.say("blocked", [`It's BLOCKED!`, `BLOCKED! They got a hand on it!`]), 1, 3, 2.5);
  if (placeKick(m)) {
    if (!good) return out();
    if (k.kind === "ExtraPoint") {
      const now = m.standing(m.rec!.score);
      if (!good.good) say(good.tick, `${t.say("xp-miss", [`He MISSED it! The extra point is no good!`, `The extra point is no good! How about that!`])} So it's ${m.scoreline(m.rec!.score)}.`, 0.8, 3, 2);
      else say(good.tick, t.say("xp", [`The kick is good. ${upper(now)}.`, `Extra point's good, and ${now.replace(/^tied/, "it's tied")}.`, `${upper(now)}.`]), 0.15, 1, 1.5);
      return out();
    }
    const up = m.last("Kick");
    if (up && heat >= 2) say(up.tick, t.say("fg-up", [`It's up...`, `The kick...`, `It's on the way...`]), 0.6, 2, 0.5);
    const s = m.rec!.score;
    say(good.tick, good.good ? t.say("fg-good", [`It's good!`, `Right down the middle!`, `Got it!`, `Good!`, `And he drills it!`, `He puts it through!`, `No doubt about it!`, `And that one's true!`]) : t.say("fg-bad", [`He missed it!`, `No good!`, `And he pushes it! No good!`, `Off to the side! No good!`]), m.late ? 1 : heat >= 2 ? 0.75 : 0.45, 3, 2);
    // The setup may have gone unsaid.
    const kicker = m.man(11);
    const from = round(k.distance);
    Object.assign(beats.at(-1)!, { of: kicker, or: good.good ? `${kicker?.last} makes it, from ${from}!` : `${kicker?.last} misses, from ${from}!` });
    const lead = [m.info.score, s].map((x) => x[m.o] - x[m.d]);
    const scores = good.good ? possessions(lead[0], lead[1]) : 0;
    const turn = good.good ? swung(lead[0], lead[1]) : "";
    const city = m.offense.city;
    return out(
      !good.good
        ? t.say("fg-none", [`And they come away with nothing.`, `No points for ${city}.`])
        : turn === "lead"
          ? t.say("fg-lead", [`And ${city} takes the lead, ${m.scoreline(s)}.`, `${city} is in front, ${m.scoreline(s)}.`])
          : turn === "tie"
            ? t.say("fg-tie", [`And we're tied, ${m.scoreline(s)}.`, `All even, at ${s[0]}.`])
            : t.say("fg-after", [scores > 0 && scores <= 3 && `${m.standing(s)}. And that makes it a ${["one", "two", "three"][scores - 1]}-possession game.`, scores === 2 && lead[1] > 0 && `${m.standing(s)}, and now ${m.defense.city} needs two scores.`, (!scores || scores > 3) && `${m.standing(s)}.`, !scores && `So it's ${m.scoreline(s)}, ${m.side(s[0] > s[1] ? 0 : 1).city}.`]),
      0.35,
    );
  }
  const catchIt = m.last("KickCatch");
  const end = r.ticks;
  if (catchIt && heat >= 2) {
    let last = catchIt.tick;
    for (const e of m.broken) {
      if (e.tick - last < 30 || end - e.tick < 20) continue;
      last = e.tick;
      say(e.tick, move(m, e), 0.75, 2, 0.4);
    }
  }
  if (r.outcome === "Touchdown") {
    const who = m.man(r.carrier);
    if (catchIt) say(catchIt.tick, `${m.nm(who)} brings it out...`, 0.4, 2);
    say((m.last("Touchdown") ?? { tick: end }).tick, t.say("ret-td", [`He's GONE! TOUCHDOWN!`, `All the way! TOUCHDOWN, ${rcv.city.toUpperCase()}!`]), 1, 3, 4);
    Object.assign(beats.at(-1)!, { of: who, or: `${who?.last} is GONE! TOUCHDOWN!` });
    return out(catchIt ? `All the way back with the ${m.kick === "Punt" ? "punt" : "kickoff"}! How about that!` : `${who?.name ?? rcv.city} takes the ${m.kick === "Punt" ? "punt" : "kickoff"} all the way back!`, 0.8);
  }
  const loose = m.last("Muff") ?? m.last("Fumble");
  const what = m.kick === "Punt" ? "punt" : "kick";
  if (loose) {
    say(loose.tick, t.say("muff", [`Oh, he can't handle the ${what}! It's loose!`, `The ${what} is on the ground!`]), 1, 3, 2);
    const hands = m.man(loose.player ?? loose.carrier);
    if (hands && beats.length) Object.assign(beats.at(-1)!, { of: hands, or: t.say("muff-who", [`${hands.last} can't handle the ${what}! It's loose!`, `The ${what} is on the ground! ${hands.last} dropped it!`]) });
    const got = m.last("Recovery");
    if (got) say(got.tick, `${m.side(m.teamOf(got.player)).city} has it!`, 0.9, 3, 4);
    return out();
  }
  if (k.kind === "Onside") {
    say(end, k.outcome === "Recovered" ? t.say("onside-got", [`They GOT it! They got it! ${m.offense.city} has the ball!`, `${m.offense.city} recovered it! Are you kidding me?`]) : t.say("onside-no", [`${rcv.city} falls on it.`, `And ${rcv.city} has it. That may be that.`]), k.outcome === "Recovered" ? 1 : 0.6, 3, 2.5);
    return out();
  }
  const back = round(k.return_yards);
  if (back >= (m.alone ? 12 : 36) && catchIt) {
    say(catchIt.tick, t.say("ret", [`${m.nm(m.man(r.carrier))}, from deep...`, `${m.nm(m.man(r.carrier))} has it...`]), 0.35, 1);
    say(end, t.say("ret-big", [`And they finally get him down! ${back} yards!`, `What a return! ${back} yards!`]), 0.85, 2, 2);
    return out();
  }
  // Ordinary kicks go by without a word, mostly: it's when the other fellow talks.
  if (k.kind === "Punt" && (k.next_yard ?? m.endYard(m.d)) <= 10 && m.endYard(m.d) > 0) say(end, t.say("pin", [`Down inside the 10. That's a beauty.`, `And they pin them deep.`]), 0.35, 1);
  else if (k.kind === "Punt" && m.alone) say(end, `${m.nm(m.man(11))} punts it ${round(k.distance)} yards!`, 0.7, 2, 2);
  else if (k.kind === "Punt" && t.chance(0.65)) say(20, t.say("punt", [`${m.nm(m.man(11))} gets it away.`, `They'll punt it back.`, `And ${m.offense.city} gives it back.`, `${m.nm(m.man(11))} punts it away.`, `So ${m.defense.city} gets it back.`]), 0.12, 1);
  return out();
}

/** Calling a man in the open field as he crosses the tens: `toGoal` yards to go, `gone` past the line. */
export function openField(m: Moment, slot: number, toGoal: number, gone: number, said: { marks: number }): Beat | null {
  if (placeKick(m) || m.heat < 2) return null;
  const t = m.talk;
  // A man bringing back a kick has been running for a while by the time he's past midfield.
  if (m.kick) {
    const own = 100 - toGoal;
    const all = m.result?.outcome === "Touchdown";
    const step = [25, 35, 50].findIndex((y, k) => own >= y && said.marks <= k);
    if (step >= 0 && own < 56) {
      said.marks = step + 1;
      const text = step === 0 ? t.say("ret-25", [`He's got a lane...`, `Finds a crease...`, `To the 25, and still going...`]) : step === 1 ? t.say("ret-35", [`The 35!`, `He's got some blockers!`, `And there's a seam!`]) : t.say("ret-50", [`Midfield!`, `He's across midfield!`, `Look out, he's at midfield!`]);
      return { tick: 0, text, energy: 0.5 + 0.15 * step + (all ? 0.1 : 0), pri: 2, late: 0.3 };
    }
    if (own < 56) return null;
    if (said.marks < 10) said.marks = 100;
  }
  const at = (text: string, energy: number): Beat => ({ tick: 0, text, energy, pri: 2, late: 0.3 });
  if (gone >= 13 && said.marks === 0 && toGoal > 12) {
    said.marks = 100;
    return at(t.say("room", ROOM.map((x) => (m.kick || m.has("Interception")) && /secondary/.test(x) ? false : x)), 0.8);
  }
  if (said.marks === 0) return null;
  const mark = Math.ceil(toGoal / 10) * 10;
  if (toGoal > 45 || mark >= said.marks || toGoal <= 3) return null;
  said.marks = mark;
  const gone2 = m.result?.outcome === "Touchdown";
  return at(mark === 10 ? t.say("ten", TEN) : gone2 && mark === 30 && t.chance(0.6) ? t.say("gone", GONE) : t.say(`mark${mark}`, [`The ${mark}!`, `To the ${mark}!`]), gone2 ? 1 : 0.9);
}
const ROOM = [`Here he comes!`, `Off he goes!`, `And there's nothing but field!`, `Watch out!`, `He's found a seam!`, `And he's into the secondary!`, `He's got room!`, `And he's loose!`, `Look out!`, `He's in the clear!`, `There he goes!`, `Nobody near him!`, `And he's through!`, `Green grass in front of him!`];
const TEN = [`The 10!`, `Inside the 10!`];
const GONE = [`He could go!`, `They're not going to catch him!`, `Nobody's going to get him!`];

/** A man down. */
export function hurt(m: Moment, man: Man, weeks: number): string {
  const t = m.talk;
  const side = m.side(m.desk.sides[0].id === man.team ? 0 : 1);
  return t.say("hurt", [`${man.name} is down for ${side.city}.`, `And we've got a man down. It's ${man.name}, of ${side.city}.`, `${man.name} is going to need some help getting off the field for ${side.city}.`]) + (weeks >= 4 ? t.say("hurt-bad", [" That does not look good.", " And I don't like the look of that."]) : "");
}

export const situation = (m: Moment): string => (m.downs ? `${ordinal(m.downs.down)} and ${m.downs.goal ? "goal" : m.downs.distance}` : "");
