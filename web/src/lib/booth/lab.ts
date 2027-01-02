// The advanced stats, from the league's own tracking outfit, Next Snap
// Stats: what a throw's chance was, how open he was, how fast he ran, what
// he got after contact, what a score did to the odds of winning. And its
// file on everybody: each team's season by the play, and each starter's at
// what his job takes, with where that ranks. That's what makes the two of
// them sound like they've spent the week on both teams.
//
// All of it is measured. The chance of a completion is fitted to 1,400
// simulated throws (how open, how far, under pressure or not), and the
// chance of winning (`chance`) to 4,000 games.

import type { Idea, Turn } from "./color.ts";
import type { Fact, FactName, Man, RateName, Side } from "./desk.ts";
import type { Moment } from "./moment.ts";
import { an, count, ordinal, round, some, upper } from "./words.ts";

const C = (text: string, energy = 0.35): Turn => ({ who: 1, text, energy });
const P = (text: string, energy = 0.25): Turn => ({ who: 0, text, energy });
export const LAB = "Next Snap Stats";

/** The home side's chance of winning, 0–1, from the score, the clock and the OVRs; `coming` is the points it can expect from where the ball is. */
export function chance(m: Moment, score: [number, number], left = m.left, coming = 0): number {
  const part = Math.sqrt(Math.max(15, left) / 3600);
  const [home, away] = m.desk.sides;
  const z = ((m.desk.title ? 0 : 0.25) + 0.3 * (home.ovr - away.ovr)) * part + (0.095 * (score[0] - score[1] + coming)) / part;
  return 1 / (1 + Math.exp(-z));
}
/** About what having the ball there is worth, in points: a little from anywhere, and nearly a touchdown at the goal line. */
export function worth(yard: number, down: number): number {
  return Math.max(0, 0.055 * yard - 0.6 + (yard > 80 ? 0.06 * (yard - 80) : 0) - (down >= 3 ? 0.9 * (down - 2) : 0));
}
/** As he'd say it: nobody's ever quite finished. */
export const percent = (p: number): number => Math.min(99, Math.max(1, Math.round(100 * p)));

/** The chance the throw on this play had of being caught, 0–1, or null if there wasn't one. */
export function caughtOdds(m: Moment): number | null {
  const e = m.last("Throw");
  if (!e || m.result?.throwaway || m.result?.kind !== "Pass") return null;
  const deep = Math.max(0, Number(e.x) - m.info.los_x);
  const z = 1.14 + 0.208 * Math.min(5, Number(e.open ?? 1)) - 0.0676 * deep - (m.result.pressure !== null ? 0.505 : 0);
  return 1 / (1 + Math.exp(-z));
}

/** What the trackers made of the play. */
export function tracked(m: Moment): Idea[] {
  const r = m.result;
  const rec = m.rec;
  if (!r || !rec || m.kick) return [];
  const t = m.talk;
  const ideas: Idea[] = [];
  const add = (key: string, score: number, again: number, make: () => Turn[]) => ideas.push({ key: `lab-${key}`, score, again, make });
  const to = m.man(r.target);
  const qb = m.passer;
  const who = m.man(r.carrier);
  const n = round(r.yards);
  const late = m.late ? 6 : 0;

  const odds = caughtOdds(m);
  if (odds !== null && to && qb) {
    const p = percent(odds);
    const caught = r.air_yards !== null && r.outcome !== "Incomplete" && r.outcome !== "Interception";
    if (caught && p <= 45 && n >= 7)
      add("odds", 76 + (45 - p) / 3 + late, 9, () => [
        C(
          t.say("lab-odds", [
            `${LAB} gave that ball ${an(p)} percent chance of being caught. ${to.last} didn't read the report.`,
            `You want to know how hard that was? Per ${LAB}, a throw like that is completed ${p} percent of the time.`,
            `That's ${an(p)} percent throw, Al. That's what the tracking says. ${qb.last} throws it anyway, and ${to.last} makes him right.`,
            `The analytics had that throw at ${p} percent to be caught. That's a play you don't get to draw up.`,
          ]),
          0.5,
        ),
      ]);
    if (r.outcome === "Incomplete" && !r.throwaway && p >= 80) add("easy", 62 + late, 14, () => [C(t.say("lab-easy", [`That one gets completed ${p} percent of the time, per ${LAB}. ${m.has("Drop") ? "You can't give those away." : "That's a free one, and they left it out there."}`, `${upper(an(p))} percent completion probability on that, and nothing to show for it. Those are the ones you think about on the plane.`]))]);
    if (caught && r.separation !== null && r.separation <= 0.9 && n >= 9) add("window", 68 + late, 16, () => [C(t.say("lab-window", [`${LAB} has ${to.last} with ${r.separation! < 0.35 ? "no separation at all" : "less than a yard of separation"} when that gets there. That's not open. That's just better.`, `There was ${r.separation! < 0.35 ? "nothing between them" : "maybe a foot of daylight"} on that, and the tracking backs me up. ${qb.last} put it in the only spot there was.`]), 0.5)]);
  }
  if (r.kind === "Run" && who && r.contact_x !== null) {
    const after = round(r.yards - Math.max(0, r.contact_x));
    if (after >= 6 && n >= 7) add("contact", 70 + after / 2, 12, () => [C(t.say("lab-contact", [`${upper(count(after))} of those came after contact. ${who.last} was supposed to be down back there.`, `${LAB} has that as ${after} yards after contact. ${who.last} earned every one of them himself.`, `The blocking got him ${round(Math.max(0, r.contact_x!))}. ${who.last} got the other ${after}.`]), 0.45)]);
  }
  if (r.outcome === "Sack" && r.ticks / 30 <= 2.5) {
    const by = m.man(m.last("Sack")?.by);
    if (by) add("quick-sack", 66, 20, () => [C(t.say("lab-sack", [`${LAB} clocks that at ${(r.ticks / 30).toFixed(1)} seconds from the snap to the sack. You can't run a play in ${(r.ticks / 30).toFixed(1)} seconds.`]), 0.5)]);
  }

  // What the score did to the odds.
  const moved = rec.score.join() !== rec.before.join();
  if (moved && m.left > 0) {
    const team = rec.score[0] > rec.before[0] ? 0 : 1;
    // He'll make the extra point.
    const after: [number, number] = [...rec.score];
    if (rec.score[team] - rec.before[team] === 6) after[team]++;
    const at = (s: [number, number], left: number, coming: number) => (team === 0 ? chance(m, s, left, coming) : 1 - chance(m, s, left, coming));
    // The ball was worth something where it was, and the other side has it next.
    const had = (m.o === 0 ? 1 : -1) * (m.downs ? worth(m.downs.yard, m.downs.down) : 0);
    const next = team === 0 ? -1 : 1;
    const [was, now] = [percent(at(rec.before, m.left, had)), percent(at(after, Math.max(0, m.left - 6), next))];
    if (now - was >= 11)
      add("swing", 70 + (now - was) / 2 + (m.period >= 4 ? 16 : late), m.period >= 4 ? 8 : 20, () => [
        C(
          t.say("lab-swing", [
            `Before that play, the analytics gave ${m.side(team).city} ${an(was)} percent chance to win this. Now it's ${now}.`,
            `That's ${an(now - was)}-point swing in win probability, Al. ${m.side(team).city} goes from ${was} percent to ${now}.`,
            `Per ${LAB}, ${m.side(team).city} was ${an(was)} percent shot to win a minute ago. It's ${now} now.`,
          ]),
          0.45,
        ),
        ...(t.chance(0.35) ? [P(t.say("lab-swing-al", [`I could feel that without the decimal points.`, `The people in the building had it about the same.`]))] : []),
      ]);
  }
  return ideas;
}

/** He was flying: this many miles an hour, at his fastest. */
export const SPRINT = 20;
export function clocked(m: Moment, mph: number): Turn[] {
  const who = m.man(m.result?.carrier);
  if (!who) return [];
  const fast = mph.toFixed(1);
  return [
    C(
      m.talk.say("lab-speed", [
        `${LAB} just sent this up, ${who.last} hit ${fast} miles an hour on that one.`,
        `${fast} miles an hour! That's what ${LAB} has for ${who.last} at his top speed. There are school zones he can't run through.`,
        `They clocked ${who.last} at ${fast} miles an hour there, Al. In pads.`,
        `${who.last} was moving at ${fast} miles an hour. I've been passed on the freeway by slower things.`,
        `If you had the angle on ${who.last}, you don't anymore. ${fast} miles an hour, per ${LAB}.`,
        `You want to know why nobody caught ${who.last}? ${fast} miles an hour, per ${LAB}.`,
      ]),
      0.5,
    ),
  ];
}

/** "Third in the league", "last in the league"; or "" in the middle, where nobody says it. */
function place(f: Fact | null | undefined, need = 0.2): string {
  if (!f || f.of < 6) return "";
  if (f.rank === 1) return "best in the league";
  if (f.rank <= Math.max(2, Math.min(8, f.of * need))) return `${ordinal(f.rank)} in the league`;
  if (f.rank === f.of) return "last in the league";
  if (f.rank > f.of - Math.max(2, Math.min(6, f.of * need))) return `${ordinal(f.rank)} out of ${f.of}`;
  return "";
}
const good = (f: Fact) => f.rank <= f.of / 2;

/** What's in the file on a player: a line for each thing he's among the best or the worst at. */
function fileOn(m: Moment, p: Man): { key: string; best: boolean; say: () => string }[] {
  const t = m.talk;
  const out: { key: string; best: boolean; say: () => string }[] = [];
  const city = m.side(m.desk.sides[0].id === p.team ? 0 : 1).city;
  const add = (what: RateName, say: (v: number, at: string, best: boolean) => (string | false)[], need = 0.2) => {
    const f = m.desk.rate(p.id, what);
    const at = place(f, need);
    if (f && at) out.push({ key: what, best: good(f), say: () => t.say(`file-${what}-${good(f) ? "up" : "down"}`, say(f.value, at, good(f))) });
  };
  const one = (x: number) => x.toFixed(1);
  const pct = (x: number) => Math.round(100 * x);
  add("perAttempt", (v, at, up) => (up ? [`${p.last} is getting ${one(v)} yards every time he throws it this year. That's ${at}.`, `Here's the number I like for ${p.last}. ${one(v)} yards an attempt this season, ${at}.`] : [`${p.last} is averaging ${one(v)} yards an attempt this season. That's ${at}, and you can see defenses creeping up on him.`]));
  add("accuracy", (v, at, up) => (up ? [`${p.last} completes ${pct(v)} percent of his throws this season, ${at}. You don't get many free plays against him.`] : [`The accuracy has been the issue for ${p.last}. ${pct(v)} percent this season, ${at}.`]));
  add("perCarry", (v, at, up) => (up ? [`${one(v)} yards a carry for ${p.last} on the year. ${upper(at)}.`, `Every time they hand it to ${p.last} this season, it's ${one(v)} yards. That's ${at}.`] : [`It's been tough sledding for ${p.last}. ${one(v)} a carry this season, ${at}.`]));
  add("afterContact", (v, at, up) => (up ? [`Per ${LAB}, ${p.last} gets ${one(v)} yards after contact on every carry this season. That's ${at}. First guy never gets him.`, `${LAB} tracks yards after contact, and ${p.last} is ${at}. ${one(v)} a carry, after he's been hit.`] : [`When somebody gets a hand on ${p.last}, that's usually it. ${one(v)} yards after contact, per ${LAB}. ${upper(at)}.`]));
  add("perCatch", (v, at, up) => (up ? [`${one(v)} yards a catch for ${p.last} this season, ${at}. He's not out there running hitches.`, `When ${p.last} catches one, it goes ${one(v)} yards. That's ${at}.`] : []));
  add("afterCatch", (v, at, up) => (up ? [`${p.last} averages ${one(v)} yards after the catch this season. ${upper(at)}, per ${LAB}. So the throw's just the beginning.`, `The analytics love ${p.last} after the catch. ${one(v)} yards a grab this season, ${at}.`] : []));
  add("hands", (v, at, up) => (up ? [`They've thrown it to ${p.last} all year, and he's caught ${pct(v)} percent of them. ${upper(at)}.`] : [`${p.last} has only come down with ${pct(v)} percent of what's been thrown to him this year. That's ${at}.`]));
  add("pressure", (v, at, up) => (up ? [`${LAB} has ${p.last} getting to the quarterback on ${pct(v)} percent of his rushes this season. That's ${at}.`, `Don't just count the sacks with ${p.last}. He gets pressure ${pct(v)} percent of the time he rushes. ${upper(at)}.`] : []));
  add("burned", (v, at, up) => (up ? [`When you throw at ${p.last} this season, you get ${one(v)} yards a try. That's ${at}. So people have stopped trying.`, `Per ${LAB}, ${p.last} gives up ${one(v)} yards a target. ${upper(at)}.`] : [`I circled ${p.last} on my sheet. ${one(v)} yards every time somebody throws at him, ${at}. ${m.side(m.desk.sides[0].id === p.team ? 1 : 0).city} has the same sheet.`]));
  add("caughtOn", (v, at, up) => (up ? [`Quarterbacks are completing ${pct(v)} percent when they go at ${p.last} this season. ${upper(at)}. That's a locked door.`] : [`They're completing ${pct(v)} percent of the throws in ${p.last}'s direction this year. That's ${at}, and it's a long season for ${city} when that happens.`]));
  add("blocking", (v, at, up) => (up ? [`I have to give you a lineman, Al. ${p.last} has allowed pressure on ${Math.max(1, pct(v))} percent of his snaps. ${upper(at)}. Nobody's ever going to put that on a shirt, so I'm saying it here.`] : []));
  return out;
}

/** What's only worth bringing up after a run, and after a catch. */
const RUNS = ["perCarry", "afterContact"];
const CATCHES = ["perCatch", "afterCatch", "hands", "perAttempt", "accuracy"];

/** The file on whoever just made the play (or was beaten on it). */
export function onFile(m: Moment): Idea[] {
  const r = m.result;
  if (!r || m.kick) return [];
  const ideas: Idea[] = [];
  const up = r.yards >= 8 || r.outcome === "Touchdown";
  const bad = r.outcome === "Incomplete" || r.outcome === "Sack" || r.outcome === "Interception" || r.yards <= 1;
  const rusher = m.man(m.last("Sack")?.by ?? m.last("Pressure")?.by);
  const broke = m.man(m.last("Breakup")?.player ?? m.last("Interception")?.player ?? m.last("PunchOut")?.player);
  const men: [Man | null, boolean, number][] = [
    [m.man(r.carrier), up, 72],
    [up && r.kind === "Pass" ? m.man(5) : null, true, 62],
    [up ? m.man(r.cover) : null, false, 68],
    [bad ? rusher : null, true, 72],
    [bad ? broke : null, true, 72],
    [r.outcome === "Incomplete" && m.has("Drop") ? m.man(r.target) : null, false, 66],
  ];
  for (const [p, best, score] of men) {
    if (!p) continue;
    const caught = r.kind === "Pass" && !r.scramble;
    for (const f of fileOn(m, p).filter((f) => f.best === best && !(caught ? RUNS : CATCHES).includes(f.key)))
      ideas.push({ key: `file:${p.id}:${f.key}`, score, tone: { id: p.id, good: f.best }, make: () => [C(f.say(), 0.35)] });
  }
  return ideas;
}

/** What a side is like by the numbers, as it's said: [when it has the ball, when it doesn't]. */
const SAID: Record<FactName, (s: Side, f: Fact, at: string) => (string | false)[]> = {
  scoring: (s, f, at) => [`${s.city} scores ${round(f.value)} a game. That's ${at}.`],
  allowed: (s, f, at) => [`This ${s.city} defense gives up ${round(f.value)} points a game, ${at}.`],
  play: (s, f, at) => [`${s.city} gets ${f.value.toFixed(1)} yards every time it snaps the ball this season. ${upper(at)}, per ${LAB}.`],
  playAllowed: (s, f, at) => [`${f.value.toFixed(1)} yards a play. That's what this ${s.city} defense allows, and it's ${at}.`],
  third: (s, f, at) => [`${s.city} converts ${round(f.value)} percent of its 3rd downs on the year. That's ${at}.`, `3rd down's been the story for ${s.city} all season. ${round(f.value)} percent, ${at}.`],
  thirdAllowed: (s, f, at) => [`On 3rd down, teams convert ${round(f.value)} percent of the time against ${s.city}. ${upper(at)}.`],
  red: (s, f, at) => [`When ${s.city} gets inside the 20, it scores a touchdown ${round(f.value)} percent of the time. ${upper(at)}.`],
  redAllowed: (s, f, at) => [`Inside the 20, this ${s.city} defense gives up a touchdown ${round(f.value)} percent of the time. That's ${at}.`],
  margin: (s, f, at) => [`Turnover margin. ${s.city} is ${f.value > 0 ? `plus ${round(f.value)}` : f.value < 0 ? `minus ${round(-f.value)}` : "even"} on the season, ${at}. You can skip the rest of the scouting report.`],
  sacks: (s, f, at) => [`${s.city} has ${some(round(f.value), "sack")} on the season, ${at}. They come from everywhere.`],
  sacked: (s, f, at) => [`${s.city} has let its quarterback get sacked ${round(f.value)} times this year. That's ${at}.`],
  carry: (s, f, at) => [`${s.city} runs it for ${f.value.toFixed(1)} yards a carry this year. ${upper(at)}.`],
  carryAllowed: (s, f, at) => [`You don't usually run on ${s.city}. Hold on, let me look. ${f.value.toFixed(1)} a carry, ${at}.`],
  drive: (s, f, at) => [`I like points per drive, because it takes the pace out of it. ${s.city}'s at ${f.value.toFixed(1)}, ${at}.`],
};
const MORE: Partial<Record<FactName, [string[], string[]]>> = {
  allowed: [[`Nobody's had an easy afternoon against them.`], [`They know it. They've been hearing about it for weeks.`]],
  play: [[`There aren't many wasted snaps.`], [`Everything's hard for them.`]],
  third: [[`That's how you keep a defense on the field until it breaks.`], [`It's hard to win when you keep handing the ball to your punter.`]],
  red: [[`They don't come away with threes.`], [`They move it, and then it dies. They've settled for a lot of field goals.`]],
  redAllowed: [[`You can go 75 yards on these guys and get three.`], [`Once you get close, you're in.`]],
  sacked: [[`You have to love those five up front.`], [`At some point he starts looking at the rush and not the receivers.`]],
  carry: [[`And everybody knows it's coming.`], [`They want to run it. They just can't.`]],
};

/** The matchup on paper: where one side's best (or worst) thing meets the other's. For when it's quiet. */
export function scouting(m: Moment): Idea[] {
  const t = m.talk;
  const ideas: Idea[] = [];
  const add = (key: string, score: number, make: () => Turn[]) => ideas.push({ key: `scout:${key}`, score, make });
  const r = m.result;
  const d = m.downs;
  for (const k of [0, 1] as const) {
    const s = m.side(k);
    const ball = m.o === k;
    for (const name of Object.keys(s.facts) as FactName[]) {
      const f = s.facts[name]!;
      const at = place(f, 0.17);
      const theirs = ["allowed", "playAllowed", "thirdAllowed", "redAllowed", "sacks", "carryAllowed"].includes(name);
      if (!at || (theirs === ball && name !== "margin") || (name === "carryAllowed" && !good(f))) continue;
      // It goes with what's going on.
      const fits = /^third/.test(name) ? d?.down === 3 : /^red/.test(name) ? (d?.yard ?? 0) >= 80 : /^carry/.test(name) ? r?.kind === "Run" : name === "sacked" || name === "sacks" ? r?.outcome === "Sack" || !!r?.pressure : null;
      add(`${name}:${k}`, fits ? 72 : fits === null ? 62 : 55, () => {
        const given = (m.rec?.score ?? m.info.score)[1 - k];
        const more = name === "allowed" && good(f) && given >= 17 ? (given > f.value ? [`You wouldn't know it from this one.`, `And look at the scoreboard.`] : undefined) : MORE[name]?.[good(f) ? 0 : 1];
        return [C(`${t.say(`scout-${name}`, SAID[name](s, f, at))}${more && t.chance(0.6) ? ` ${t.say(`scout-${name}-${good(f)}`, more)}` : ""}`)];
      });
    }
    // Somebody out there worth a word, whether or not he's done anything.
    for (const p of s.stars.slice(0, 14)) for (const f of fileOn(m, p).filter((f) => f.best)) add(`${p.id}:${f.key}`, 57 + p.pct / 20, () => [C(f.say())]);
  }
  // One side's strength on the other's weakness.
  for (const [k, a, b, what] of [[m.o, "play", "playAllowed", "yards a play"], [m.o, "third", "thirdAllowed", "3rd down"], [m.o, "red", "redAllowed", "the red zone"], [m.o, "carry", "carryAllowed", "yards a carry"]] as const) {
    const [us, them] = [m.side(k), m.side(1 - k)];
    const [x, y] = [us.facts[a], us === them ? undefined : them.facts[b]];
    if (!x || !y || x.of < 8) continue;
    const [top, low] = [x.of * 0.25, x.of * 0.75];
    if ((x.rank <= top && y.rank > low) || (x.rank > low && y.rank <= top))
      add(`meet-${a}:${k}`, 70, () => [
        C(
          x.rank <= top
            ? t.say("scout-edge", [`I put this at the top of my notes. ${us.city} is ${ordinal(x.rank)} in the league in ${what}. ${them.city}'s defense is ${ordinal(y.rank)}. That's where I'd live.`, `On paper, here's the mismatch. ${upper(what)}. ${us.city}'s offense is ${ordinal(x.rank)}, ${them.city}'s defense is ${ordinal(y.rank)}.`])
            : t.say("scout-wall", [`This is the problem for ${us.city} today. ${ordinal(x.rank)} in the league in ${what}, and they've drawn the ${ordinal(y.rank)}-ranked defense at it.`, `${upper(what)}. ${us.city} is ${ordinal(x.rank)}, and ${them.city}'s defense is ${ordinal(y.rank)}. You'd rather not need it today.`]),
        ),
      ]);
  }
  return ideas;
}
