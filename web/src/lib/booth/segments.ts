// The booth's set pieces: the open before the kickoff, the start of a
// quarter, the score if it changed between two key moments, a play watched
// again, one from the best of the week, and the sign-off. They're short:
// the game is going on underneath them.

import { isTry, swings, type Book, type Rec } from "./book.ts";
import { quarter } from "./calls.ts";
import { dayOf, jobOf, type Idea, type Turn } from "./color.ts";
import { standIn, type Desk, type Man, type Side } from "./desk.ts";
import type { Moment } from "./moment.ts";
import { half } from "./odds.ts";
import { count, list, round, some, spokenFor, times, upper, type PhraseBook } from "./words.ts";

const P = (text: string, energy = 0.25): Turn => ({ who: 0, text, energy });
const C = (text: string, energy = 0.3): Turn => ({ who: 1, text, energy });

export const BOOTH = ["AI Michaels", "Claude Collinsworth"] as const;

// ---- Before the kickoff ----

/** Hello, and why this game matters. */
export function opening(desk: Desk, t: PhraseBook, key: boolean): Turn[] {
  const [home, away] = desk.sides;
  const where = desk.title ? `the championship game` : home.city;
  const hello = t.say("hello", [
    `Hello again everybody, and welcome to ${where}! ${BOOTH[0]}, alongside ${BOOTH[1]}.`,
    `Good evening from ${where}. ${BOOTH[0]} here, with ${BOOTH[1]}.`,
    `We are live in ${where}! ${BOOTH[0]} and ${BOOTH[1]} with you, all systems running.`,
  ]);
  // The stakes come first where there are some; otherwise the number has to be out before the kickoff.
  if (desk.title) return [P(`${desk.sides[1].name}, ${desk.sides[0].name}, for the championship! ${BOOTH[0]}, with ${BOOTH[1]}.`, 0.6)];
  if (key || !desk.playoffs) return [P(t.say("hello-key", [`${away.city} at ${home.city}! ${BOOTH[0]}, with ${BOOTH[1]}.`, `Hello from ${where}, where ${away.city} is in town. ${BOOTH[0]}, with ${BOOTH[1]}.`, `It's ${away.city} and ${home.city}. ${BOOTH[0]} and ${BOOTH[1]} with you!`]), 0.45)];
  return [P(hello, 0.45), ...stakes(desk, t)];
}

/** Why this game matters, or how the two of them come into it. */
export function stakes(desk: Desk, t: PhraseBook): Turn[] {
  const [home, away] = desk.sides;
  if (desk.title) return [P(`${away.name}, ${home.name}, and the winner is the champion.`, 0.5), C(t.say("title", [`You play a whole season for three hours like this, Al. I've got goosebumps, and I don't even have skin.`, `One game. Leave all of it out there.`]), 0.5)];
  if (desk.playoffs) return [P(`It's the ${desk.round.replace(/s$/, "")}, ${away.city} and ${home.city}. Win, or go home.`, 0.45), C(t.say("po", [`And it's a different kind of football. Every mistake is twice as big.`, `Throw the records out. Somebody's season ends tonight.`]), 0.4)];
  if (!desk.underway) return [P(t.say("week1", [`Week 1. Everybody's undefeated, and everybody's going to the title game.`, `A brand new season, and nobody's lost yet.`]), 0.4), C(t.say("week1-c", [`I've been waiting for this since the last one ended.`, `I love week 1. Nobody knows anything, and we all pretend.`]), 0.45)];
  const [a, h] = [away.wins - away.losses, home.wins - home.losses];
  if (a >= 2 && h >= 2) return [P(`Two good football teams tonight. ${away.city} is ${away.record}, ${home.city} is ${home.record}.`, 0.35), C(t.say("good", [`This is one you circle.`, `These two might be seeing each other again later on.`]), 0.4)];
  if (a <= -2 && h <= -2) return [P(`${away.city} is ${away.record}, ${home.city} is ${home.record}, and we're all professionals here.`), C(t.say("bad", [`Somebody has to win, Al. It's a rule.`, `You say that, and these are always the ones that go to overtime.`]))];
  if (away.record === home.record) return [P(t.say("records-same", [`Both of these teams are ${home.record}.`, `${away.city} and ${home.city}, and they're both ${home.record}.`]))];
  return [P(t.say("records", [`${away.city} comes in at ${away.record}, ${home.city} is ${home.record}.`, `${away.city}, ${away.record}, at ${home.city}, ${home.record}.${desk.divisional ? " And it's a division game." : ""}`]))];
}

/** A starter worth this much is missed by more than his coaches. */
const MISSED = 66;

/** Who isn't playing tonight, who is again, and what it means. `told`: the men whose jobs somebody else has, as far as it was said. */
export function report(desk: Desk, t: PhraseBook, key: boolean): { first: Turn[]; turns: Turn[]; told: number[] } {
  const turns: Turn[] = [];
  const none = { first: [] as Turn[], turns, told: [] as number[] };
  const out = desk.sides.map((s) => s.missing.filter((p) => p.ovr >= MISSED || p.group === "QB"));
  // The quarterback first, whoever he is.
  const weight = (p: Man) => p.ovr + (p.group === "QB" ? 40 : 0);
  const worst = out.flat().sort((a, z) => weight(z) - weight(a))[0];
  if (key) {
    if (!worst || (worst.group !== "QB" && worst.pct < 85)) return none;
    const s = desk.sides[worst.team === desk.sides[0].id ? 0 : 1];
    const sub = standIn(s, desk.men, worst);
    return { first: [], turns: [P(`${s.city} is without ${worst.name}, the ${jobOf(worst)}.${worst.group === "QB" && sub ? ` So it's ${sub.name} at quarterback.` : ""}`, 0.25)], told: sub ? [sub.id] : [] };
  }
  const names = (men: Man[]) => {
    const some2 = men.slice(0, 2).map((p) => `${p.name}, the ${jobOf(p)}`);
    return some2.length === 1 ? some2[0] : `${some2[0]}, and ${some2[1]}`;
  };
  const more = (men: Man[]) => (men.length > 2 ? ` ${upper(some(men.length - 2, "other starter"))} out, too.` : "");
  const back = desk.sides
    .flatMap((s) => s.stars.slice(0, 10).map((p) => ({ s, p, n: desk.back(p.id) })))
    .filter((x) => x.n > 0 && (x.p.pct >= 70 || x.p.group === "QB"))
    .sort((a, z) => weight(z.p) - weight(a.p))[0];
  if (!worst) {
    if (!back && desk.underway && desk.week >= 4 && t.chance(0.5)) turns.push(P(t.say("healthy", [`And nobody of note on the injury report, on either side.`, `Both of these teams are about as healthy as you get this time of year.`])), C(t.say("healthy-c", [`So nobody gets to use that one tomorrow morning.`, `Good. I want to see everybody's best guys out there.`])));
  } else {
    const order = out[0].includes(worst) ? [0, 1] : [1, 0];
    const [a, b] = order.map((k) => ({ s: desk.sides[k], men: [...out[k]].sort((x, z) => weight(z) - weight(x)) }));
    // The big one is news, so it comes first thing; the rest can wait for the number.
    const [top, ...others] = a.men;
    const job = jobOf(top);
    none.first.push(P(t.say("report", [`And no ${top.name} for ${a.s.city} tonight. The ${job} is out.`, `The news tonight, ${a.s.city} ${job} ${top.name} isn't playing.`, `${a.s.city} is without its ${job}, ${top.name}.`]), 0.3));
    const sub = standIn(a.s, desk.men, worst);
    if (sub) turns.push(C(means(t, desk.sides[1 - order[0]], worst, sub)));
    if (others.length) turns.push(P(t.say("report-more", [`${a.s.city} is also missing ${names(others)}.${more(others)}`, `They're down ${names(others)}, too.${more(others)}`.replace("They're", `${a.s.city} is`)])));
    if (sub) none.told.push(sub.id);
    if (b.men.length) turns.push(P(t.say("report-also", [`And on the other side, ${b.s.city} won't have ${names(b.men)}.${more(b.men)}`, `${b.s.city} is down ${names(b.men)}.${more(b.men)}`])));
  }
  if (back) turns.push(P(t.say("back", [`And ${back.p.name} is back for ${back.s.city}, after missing ${some(back.n, "game")}.`, `Good news for ${back.s.city}, though. ${back.p.name} plays tonight. He's been out ${some(back.n, "week")}.`])), C(t.say("back-c", [`Watch the first time he takes a hit. Then we'll know how healthy he is.`, `That changes the whole list of plays you can call. They've missed him.`, `They'll say he's a hundred percent. Nobody's a hundred percent.`])));
  return none;
}

/** What it does to a team to be without him. */
function means(t: PhraseBook, other: Side, gone: Man, sub: Man): string {
  const drop = gone.ovr - sub.ovr;
  const [G, N] = [gone.last, sub.name];
  if (drop <= 3) return t.say("means-fine", [`I don't think you'll notice much without ${G}. ${N} steps in, and I've got the two of them about even.`, `Losing ${G} matters less than you'd think. ${N} can play.`]);
  switch (gone.group) {
    case "QB":
      return t.say("means-qb", [`Without ${G}, everything changes. It's ${N}, so you run it, you throw it short, and you ask your defense to win you a game.`, `With ${G} out, it's ${N} at quarterback. ${other.city} is going to blitz him on the first 3rd down, and we'll find out a lot right there.`]);
    case "WR":
    case "TE":
      return t.say("means-wr", [`${G} is the man everybody has to cover. Without him, that extra safety gets to go do something else. It makes it harder on all of them.`, `With ${G} out, it's ${N} in his spot. Nobody on the ${other.city} defense lost any sleep over ${N}.`]);
    case "RB":
      return t.say("means-rb", [`Without ${G}, it's ${N} carrying the ball. The blocking's the same. It's the yards after the blocking that you miss.`, `You lose more than the runs with ${G}. He's the one who picks up the blitz. Now that's ${N}'s job.`]);
    case "OL":
      return t.say("means-ol", [`With ${G} out, ${N} has to play on that line, and ${other.city} is going to put its best rusher right across from him.`, `Nobody talks about it when a lineman like ${G} is out. I'm talking about it. Watch ${N} tonight, because ${other.city} will be.`]);
    case "CB":
    case "S":
      return t.say("means-db", [`${N} is out there for ${G}, and if I'm calling plays for ${other.city}, I'm throwing at him until somebody tells me to stop.`, `${G} is the one who cleans up everybody's mistakes. With ${N} back there, the mistakes turn into touchdowns.`]);
    case "DL":
      return t.say("means-dl", [`With ${G} out, that's most of their pass rush in a sweatsuit. ${other.city}'s quarterback slept very well last night.`, `Without ${G}, they might have to blitz to get there. And then you're asking your corners to hold up.`]);
    default:
      return t.say("means-lb", [`${G} gets everybody lined up. Now that's ${N}, and the first few drives could be a little messy.`, `With ${G} out, I'd run it right at ${N} and see what happens.`]);
  }
}

// ---- Quarters ----

/** The start of a quarter: where it stands, and at the half what decided it. */
export function newQuarter(m: Moment, key: boolean): Turn[] {
  const t = m.talk;
  const s = m.info.score;
  const stand = m.standing(s);
  const stats = m.before.stats;
  if (m.period > 4) return [P(`We're tied at ${s[0]}, and we are going to overtime!`, 0.75), ...(key ? [] : [C(t.say("ot", [`Free football! Next mistake loses it.`, `*Sixty minutes wasn't enough to converge. Let's keep going.`]), 0.55)])];
  const close = m.period === 4 && Math.abs(s[0] - s[1]) <= 8;
  if (key) return [P(`${upper(quarter(m.period))} quarter. ${upper(stand)}.`, close ? 0.5 : 0.25)];
  if (m.period !== 3) return [P(t.say("quarter", [`We go to the ${quarter(m.period)}. ${upper(stand)}.`, `Start of the ${quarter(m.period)}, and ${stand === "no score" ? "no score yet" : stand}.`, `${upper(quarter(m.period))} quarter now.`]), close ? 0.5 : 0.25)];
  const give = [0, 1].map((k) => stats[k].interceptions + stats[k].fumbles_lost);
  const gain = [0, 1].map((k) => round(stats[k].pass_yards + stats[k].rush_yards - stats[k].sack_yards));
  const up = s[0] === s[1] ? -1 : s[0] > s[1] ? 0 : 1;
  const more = gain[0] >= gain[1] ? 0 : 1;
  const city = (k: number) => m.side(k).city;
  const gap = Math.abs(gain[0] - gain[1]);
  const why =
    give[0] !== give[1] && Math.max(...give) >= 2 && up !== (give[0] > give[1] ? 0 : 1)
      ? t.say("half-give", [`And you can forget the rest of it. ${city(give[0] > give[1] ? 0 : 1)} gave it away ${times(Math.max(...give))} in the first half. You can't play from there.`])
      : up >= 0 && more !== up && gap >= 40
        ? t.say("half-odd", [`Here's what's strange. ${city(more)} has been the better team, and ${city(more)} is losing. They keep moving it, and they keep coming up empty.`])
        : up >= 0 && more === up && gap >= 90 && Math.abs(s[0] - s[1]) >= 10
          ? t.say("half-rout", [`And it's been every bit that one-sided. ${city(1 - more)} needs to come out and hit somebody, right now, first drive.`])
          : t.say("half-even", [`First drive of the second half, Al. I think it's the most important drive in football, and nobody ever talks about it.`, `I want to see who changed something in there. Somebody always changes something.`]);
  const star = best(m);
  // The number that tells it, whatever the story is.
  const per = [0, 1].map((k) => (stats[k].pass_yards + stats[k].rush_yards - stats[k].sack_yards) / Math.max(1, stats[k].pass_attempts + stats[k].sacks + stats[k].rushes));
  const thirds = [0, 1].map((k) => `${stats[k].third_conversions} of ${stats[k].third_downs}`);
  const converts = [0, 1].map((k) => stats[k].third_conversions / Math.max(1, stats[k].third_downs));
  const j = converts[0] >= converts[1] ? 0 : 1;
  const sheet =
    converts[j] - converts[1 - j] >= 0.25 && Math.min(stats[0].third_downs, stats[1].third_downs) >= 4
      ? t.say("half-third", [`On my halftime sheet, I've circled 3rd down. ${city(j)} is ${thirds[j]}. ${city(1 - j)} is ${thirds[1 - j]}.`])
      : Math.abs(per[0] - per[1]) >= 1.2
        ? t.say("half-per", [`${city(per[0] > per[1] ? 0 : 1)} got ${Math.max(...per).toFixed(1)} yards a play in that half. The other guys got ${Math.min(...per).toFixed(1)}. That's the line on my sheet I keep looking at.`])
        : t.say("half-sheet", [`${city(0)} had ${gain[0]} yards in the first half, ${city(1)} had ${gain[1]}. ${gap < 40 ? "That's about as even as it gets, so it comes down to who changes what." : "That's the sheet. Now somebody has to do something about it."}`, gap >= 40 && `${gain[more]} yards for ${city(more)} in the first half. ${gain[1 - more]} for ${city(1 - more)}.`]);
  return [P(t.say("half", [`Second half under way. ${upper(stand)}.`, `And we're back at it. ${upper(stand)}.`]), 0.3), C(why), C(sheet), ...(star ? [C(t.say("half-star", [`And ${star.last} has been the best player out there. ${upper(dayOf(m, star))}.`, `If you're just joining us, the name to know is ${star.last}. ${upper(dayOf(m, star))}.`, `${star.last} was the story of that first half for me. ${upper(dayOf(m, star))}.`]))] : [])];
}

/** The player with the best day so far, one of the `winner`'s unless another's was far better. */
function best(m: Moment, winner?: number): Man | null {
  let top: [number, Man] | null = null;
  for (const [team, l] of m.before.players.flatMap((ps, k) => ps.map((l) => [k, l] as const))) {
    const p = m.desk.men.get(l.id);
    if (!p) continue;
    const v = (k: string) => l[k] ?? 0;
    const points =
      0.04 * v("pass_yards") + 4 * v("pass_tds") - 2 * v("interceptions_thrown") + 0.1 * (v("rush_yards") + v("receiving_yards")) + 4 * (v("rush_tds") + v("receiving_tds")) + 0.3 * v("receptions") + (v("pass_attempts") >= 18 && v("completions") >= 0.72 * v("pass_attempts") ? 5 : 0) + 4 * v("sacks") + 5 * v("interceptions") + 0.7 * v("tackles") + 2 * v("passes_defended") + 3 * v("forced_fumbles");
    const worth = winner === undefined || team === winner ? points : points / 2.5;
    if (p.group !== "K" && p.group !== "P" && (!top || worth > top[0])) top = [worth, p];
  }
  return top && top[0] >= 8 ? top[1] : null;
}

/** Everybody who had a day worth reading out, best first. */
function days(m: Moment): { p: Man; points: number }[] {
  return m.before.players
    .flat()
    .map((l) => {
      const v = (k: string) => l[k] ?? 0;
      const yds = Math.max(v("rush_yards"), v("receiving_yards"));
      const points = Math.max(yds >= 90 ? yds / 25 + 2 * (v("rush_tds") + v("receiving_tds")) : 0, v("pass_yards") >= 250 && v("pass_tds") >= 2 ? v("pass_yards") / 80 + v("pass_tds") : 0, v("sacks") + v("interceptions") >= 2 ? 2.2 * (v("sacks") + v("interceptions")) : 0);
      return { p: m.desk.men.get(l.id), points };
    })
    .filter((x): x is { p: Man; points: number } => !!x.p && x.points > 0)
    .sort((a, z) => z.points - a.points);
}

// ---- Between key moments ----

/** The score, if it changed since the last moment shown, and nothing if it didn't. */
export function recap(m: Moment, was: Rec, gap: Rec[]): Turn[] {
  const scored = gap.filter((r) => !isTry(r) && r.score.join() !== r.before.join());
  const last = scored.at(-1);
  if (!last || was.score.join() === m.info.score.join()) return [];
  const k = last.score[0] > last.before[0] ? 0 : 1;
  const s = m.info.score;
  const how = scored.length > 1 ? "A little more scoring since then" : last.score[k] - last.before[k] === 3 ? `A field goal for ${m.side(k).city}` : last.score[k] - last.before[k] === 2 ? `A safety for ${m.side(k).city}` : `${m.side(k).city} scored`;
  return [P(`${how}, and it's ${s[0] === s[1] ? `tied at ${s[0]}` : m.scoreline(s)}.`)];
}

// ---- A play watched again ----

/** Over a replay of the last play. */
export function rewatch(m: Moment): Turn[] {
  const t = m.talk;
  const r = m.result;
  if (!r) return [C(t.say("look", [`Let's take another look at this.`, `Here it is again.`]))];
  const to = m.man(r.target);
  const cover = m.man(r.cover);
  const who = m.man(r.carrier);
  const lead = t.say("again-look", [`Here it is again.`, `Let's look at that one more time.`, `*Let me regenerate that for you.`, `Watch this.`]);
  if (r.outcome === "Sack") {
    const sack = m.last("Sack");
    const beat = m.events.find((e) => e.type === "BeatBlock" && e.rusher === sack?.by);
    return [C(`${lead} Keep your eye on ${m.man(sack?.by)?.last ?? "the rush"}${beat ? `. ${upper(String(beat.using))} on ${m.man(beat.blocker)?.last ?? "his man"}, and he's home` : ""}. ${(r.ticks / 30).toFixed(1)} seconds from snap to sack.`)];
  }
  if (r.outcome === "Interception") return [C(`${lead} Watch ${m.man(m.last("Interception")?.player)?.last ?? "the defender"}. He never takes his eyes off the quarterback, and he's moving before the ball is.`)];
  if (r.kind === "Pass" && to && r.air_yards !== null) return [C(`${lead} ${to.last} ${cover ? `on ${cover.last}, ` : ""}${r.separation !== null ? `${r.separation < 1.5 ? "no room at all" : `${r.separation.toFixed(1)} yards of separation`}` : "all by himself"} when it gets there${r.time_to_throw ? `. The ball's out in ${r.time_to_throw.toFixed(1)} seconds` : ""}.`)];
  if (r.kind === "Run" && who) return [C(`${lead} ${who.last} ${(r.contact_x ?? 0) >= 3 ? `gets ${round(r.contact_x ?? 0)} yards before anybody touches him` : "has somebody on him almost right away"}${m.broken.length ? `, and he makes ${count(m.broken.length)} miss` : ""}.`)];
  return [C(lead)];
}

// ---- One of the best plays ----

/** Leading into a play from the week's or the season's best, over the teams lining up: the most of it there's `time` for, s. */
export function clipOpen(m: Moment, t: PhraseBook, o: { rank: number; of: "week" | "season" }, time: number): Turn {
  const n = `Number ${count(o.rank)}`;
  const [home, away] = [m.side(0).city, m.side(1).city];
  const kicker = m.man(11);
  const long = m.downs ? 100 - m.downs.yard + 17 : 0;
  const first = o.rank === 1;
  const all =
    m.kick === "Field Goal" && kicker && long
      ? [`${n}. ${kicker.last}, from ${long} yards, for ${m.offense.city}.`, `${n}. ${kicker.last}, from ${long}.`]
      : first
        ? [t.say("clip-1", [`And the play of the ${o.of}. ${away} at ${home}.`, `And here it is, number one. ${away} at ${home}.`]), `And the play of the ${o.of}.`]
        : [t.say("clip", [`${n}. ${away} at ${home}.`, `At number ${count(o.rank)}, ${away} and ${home}.`]), m.kick ? "" : `${n}. ${m.offense.city} with the ball.`, m.kick ? "" : `${n}. ${m.offense.city}.`];
  const fits = all.find((x) => x && spokenFor(x) / 1.1 <= time);
  return P(fits ?? `${n}.`, first ? 0.55 : 0.3);
}

/** Why it's one of the best: whatever sets it apart from the plays around it. */
export function whyBest(m: Moment): Idea[] {
  const r = m.result;
  const rec = m.rec;
  if (!r || !rec) return [];
  const t = m.talk;
  const ideas: Idea[] = [];
  const add = (key: string, score: number, options: (string | false)[], energy = 0.5) => ideas.push({ key: `why-${key}`, score, make: () => [C(t.say(`why-${key}`, options), energy)] });
  const team = rec.score[0] > rec.before[0] ? 0 : rec.score[1] > rec.before[1] ? 1 : rec.turnover ? m.d : m.o;
  const city = m.side(team).city;
  const [was, now] = [rec.before[team] - rec.before[1 - team], rec.score[team] - rec.score[1 - team]];
  const late = m.period >= 4 && Math.abs(was) <= 8;
  const clock = m.period > 4 ? "in overtime" : m.clock < 60 ? `with ${round(m.clock)} seconds left` : `with ${some(Math.round(m.clock / 60), "minute")} left`;
  const n = round(r.yards);
  const who = m.man(r.carrier);
  const X = who?.last ?? "he";
  const back = r.kick ? round(r.kick.return_yards) : 0;
  const td = now - was >= 6;
  const broke = m.broken.length;
  // Each is one sentence that says it, short enough to get in after the play.
  // The moment.
  if (m.period > 4 && rec.turnover && td) add("ot", 135, [`That won the game, in overtime. The defense ended it.`]);
  else if (m.has("Interception") && m.has("Fumble")) add("both", 140, [`Picked off, and then fumbled, and ${city} comes up with it. Two turnovers on one snap.`]);
  else if (late && was <= 0 && now > 0 && m.clock > 300 && m.period === 4) add("fourth-lead", 106, [`That put ${city} in front in the fourth quarter.`, `${city} took the lead on that, and it was late in the game.`]);
  if (late && was <= 0 && now > 0 && m.clock <= 300) add("lead", 130, [`${city} was ${was === 0 ? "tied" : "behind"} ${clock}, and that put them in front.`, `That gave ${city} the lead ${clock}. That's why it's here.`, `It's all about when. ${upper(clock)}, and ${city} takes the lead.`]);
  else if (late && was < 0 && now === 0) add("tie", 126, [`That tied the game ${clock}. That's why it's here.`, `They were finished without it. It's a tie game ${clock}.`]);
  else if (late && rec.turnover && m.clock <= 120) add("saved", 126, [`A one-score game ${clock}, and ${city} takes the ball away.`, `That sealed it, ${clock}. You can't ask for more.`]);
  // The play.
  if (m.trick && n >= 12) add("trick", 124, [m.trick === "flea" && `A flea flicker that worked! I'd put every one of them on the list.`, m.trick === "hb" && `The running back threw that! That's an automatic bid.`]);
  if (rec.turnover && td) add("pick-six", 122, [`The takeaway and the touchdown, all on one snap. Nothing beats that.`, `That's a fourteen-point swing, and it took one play.`, `One team was driving, and the other one scored. That gets you on here.`]);
  if (broke >= 3) add("broke", 118 + broke, [`${upper(count(broke))} men had a shot at ${X}, and none of them got him.`, `It's on the list for the ${count(broke)} tackles ${X} got out of.`, `I counted ${count(broke)} missed tackles. Nobody wants to watch that film.`]);
  if (back >= 60) add("return", 117, [`You just don't see many kicks come back ${back} yards.`, `${back} yards on a return. All ten other guys had to block for that.`]);
  if (n >= 70 && !rec.turnover && !r.kick) add("long", 116, [`${n} yards. That's a whole drive in one snap.`, `You can wait all year for a play that goes ${n} yards.`, `${n} yards, and nobody got near him at the end.`, `When you go ${n} yards on one snap, you get your own spot on the list.`, `From ${n} yards away, you're supposed to need ten plays.`, `That defense did its job for one second too few. ${n} yards.`]);
  else if (n >= 40 && td && !r.kick) add("bomb", 108, [`You only get a few touchdowns a week from ${n} yards out.`, `Somebody on that defense was hoping we'd skip this one.`, `A ${n}-yard touchdown. That's what people pay for.`.replace(/^A (8|11|18)/, "An $1"), r.kind === "Pass" && (r.air_yards ?? 0) >= 25 && `${round(r.air_yards!)} of those yards were in the air. That's the throw of the day.`]);
  if (r.kick?.kind === "FieldGoal" && r.kick.distance >= 50) add("kick", 131, [`A lot of coaches won't even try one from ${round(r.kick.distance)}.`, `${round(r.kick.distance)} yards is a long way to kick anything. That's why it's here.`]);
  if (m.downs?.down === 4 && rec.converted && !r.kick) add("fourth", 112, [`It was 4th down, and they didn't have to go. That's what makes it.`, `Miss that on 4th down, and it's the other team's ball.`]);
  if (rec.turnover && !td) add("take", 104, [(m.downs?.yard ?? 0) >= 80 && `They were about to score, so that took points off the board.`, `I'd take a play like that over a forty-yard gain.`, `Somebody had to go and get that ball. It didn't just fall to him.`]);
  if (r.outcome === "Sack" && m.downs && m.downs.down >= 3) add("sack", 100, [`A sack on 3rd down is as good as a takeaway.`, `3rd down, and that sack ended the whole drive.`]);
  if (broke > 0 && broke < 3 && (n >= 20 || td || back >= 40)) add("move", 102, [`${X} makes ${broke === 1 ? "one man" : "two men"} miss, and that's why we're watching it.`, `If ${X} goes down on first contact, nobody remembers this play.`]);
  if (n >= 25 && !rec.turnover && !r.kick) add("gain", 96, [n >= 45 && `Most drives don't go ${n} yards. That was one snap.`, n >= 40 && !td && `That's ${n} yards, and it flipped the whole field.`, `You don't need many plays of ${n} yards to win a game.`, td && `Nobody draws that up and expects a touchdown from ${n} yards out.`, !td && `They needed a big one, and they got ${n} yards.`]);
  if (back >= 12 && back < 60 && !td) add("back", 95, [`That's ${back} yards the offense didn't have to go and get.`, `He got ${back} yards with ten people running right at him.`]);
  // Nothing else to say for it: it got there.
  if (!ideas.length && td) add("score", 94, [`It isn't the longest one on the list, but it put six on the board.`, `They had to earn every yard of that touchdown.`]);
  return ideas;
}

/** The side that lost got level again after being down the most it was. */
function level(log: Rec[], up: number, most: number): boolean {
  let low = false;
  for (const r of log) {
    const by = r.score[up] - r.score[1 - up];
    if (by >= most) low = true;
    else if (low && by <= 0) return true;
  }
  return false;
}

// ---- The end ----

/** The final score, what the game's stories came to (`closes`), and good night. */
export function signOff(desk: Desk, book: Book, m: Moment, closes: Turn[], key: boolean): Turn[] {
  const t = m.talk;
  const s = book.log.at(-1)?.score ?? [0, 0];
  const [home, away] = desk.sides;
  const champ = s[0] > s[1] ? home : away;
  const bye = [
    desk.title ? P(`For ${BOOTH[1]}, I'm ${BOOTH[0]}. Good night, and congratulations to ${champ.city}.`) : P(t.say("goodnight", [`For ${BOOTH[1]}, I'm ${BOOTH[0]}. Good night, everybody.`, `For ${BOOTH[1]} and our whole crew, ${BOOTH[0]} saying so long from ${home.city}.`])),
    C(t.say("bye", [!desk.title && `So long, Al. Same weights, same time next week?`, `Good night, folks. Don't forget to save your progress.`, `Good night, everybody. That one's going in the training set.`, `Good night, Al. Tell the linemen I love them.`]), 0.4),
  ];
  if (s[0] === s[1]) return [P(`And that's it! It ends in a tie, ${s[0]} to ${s[1]}.`, 0.5), C(`Nobody knows how to feel about that one, Al. Me neither.`), ...closes, ...bye];
  const up = s[0] > s[1] ? 0 : 1;
  const [won, lost] = up === 0 ? [home, away] : [away, home];
  const margin = Math.abs(s[0] - s[1]);
  const score = `${Math.max(...s)} to ${Math.min(...s)}`;
  const turns: Turn[] = [];
  if (desk.title) turns.push(P(`It's over! The ${won.name} are the CHAMPIONS! ${score}!`, 1));
  else if (lost.ovr - won.ovr >= 4) turns.push(P(t.say("upset-final", [`And that's the ballgame! ${won.city} pulls off the upset, ${score}! Do you believe in machine learning? YES!`, `It's over, and ${won.city} has done it! ${score}! How about that!`]), 0.95));
  else turns.push(P(t.say("final", [`And that'll do it! ${won.city} wins it, ${score}.`, `That's the ballgame. The ${won.name} win it, ${score}.`, `It's final. ${won.city} ${margin >= 17 ? "rolls" : margin <= 3 ? "survives" : "takes it"}, ${score}.`]), margin <= 8 ? 0.75 : 0.4));
  if (Math.min(...s) === 0) turns.push(P(t.say("shutout", [`It's a shutout. ${lost.city} never got on the board.`, `And ${won.city} pitches a shutout.`]), 0.4));
  const most = swings(book.log).most[up];
  if (margin <= 8 && most >= 17) turns.push(P(level(book.log, up, most) ? `${lost.city} was down ${most}, came all the way back, and it still wasn't enough.` : `${lost.city} was down ${most}, and made a game of it.`, 0.4));
  // For those who had a number in mind.
  const line = desk.odds.spread - 0;
  if (desk.odds.favorite === up && margin !== line && Math.abs(margin - line) <= 1) turns.push(P(t.say("hook", margin > line ? [`The number was ${half(line)}, by the way. ${margin} will do nicely, for some of you.`] : [`The number was ${half(line)}, by the way. ${upper(count(margin))} won't do it. My condolences, to some of you.`])));
  const star = best(m, up);
  if (star && star.team !== won.id) turns.push(C(`You hate to see this one wasted. ${star.name}, ${dayOf(m, star)}, and it still wasn't enough.`, 0.4));
  else if (star) turns.push(C(t.say("game-ball", [`The game ball goes to ${star.name}. ${upper(dayOf(m, star))}.`, `Give me ${star.name} for the game ball. ${upper(dayOf(m, star))}, and it felt like more.`, `It has to be ${star.name}, Al. ${upper(dayOf(m, star))}.`, `${star.name} was the best player on that field tonight. ${upper(dayOf(m, star))}.`, `If I'm picking one guy, it's ${star.name}. ${upper(dayOf(m, star))}.`, `${star.name}! ${upper(dayOf(m, star))}. Somebody carry him off the field.`]), 0.5));
  if (key) return [...turns, ...closes, bye[0]];
  // And the others who had a day.
  const rest = days(m).filter((x) => x.p.id !== star?.id);
  const told = (p: Man) => closes.some((c) => c.text.includes(p.last) || c.text.includes(p.name));
  const mate = rest.find((x) => x.p.team === won.id && !told(x.p));
  const other = rest.find((x) => x.p.team === lost.id && (!star || star.team === won.id) && !told(x.p));
  const wild = m.before.players[1 - up].map((l) => ({ p: desk.men.get(l.id), n: l.interceptions_thrown ?? 0 })).find((x) => x.n >= 3);
  if (mate) turns.push(P(t.say("also", [`${mate.p.name} had a day, too. ${upper(dayOf(m, mate.p))}.`, `And don't leave out ${mate.p.name}. ${upper(dayOf(m, mate.p))}.`, `${mate.p.name} finishes with ${dayOf(m, mate.p)}.`])));
  if (other) turns.push(P(t.say("also-lost", [`For ${lost.city}, ${other.p.name} had ${dayOf(m, other.p)}.`, `${other.p.name} gave ${lost.city} what he had. ${upper(dayOf(m, other.p))}.`])));
  if (wild?.p) turns.push(C(`And it's hard to win when ${wild.p.name} throws ${count(wild.n)} interceptions. You can't hide from that one.`));
  const c = swings(book.log);
  const give = [0, 1].map((k) => m.before.stats[k].interceptions + m.before.stats[k].fumbles_lost);
  const hole = c.most[up === 0 ? 1 : 0];
  if (hole >= 10) turns.push(C(`And don't forget, ${won.city} was down ${hole} in this thing. That tells you something about that locker room.`, 0.4));
  else if (give[1 - up] - give[up] >= 2) turns.push(C(`${lost.city} gave it away ${times(give[1 - up])}, and I could stop right there. You don't win like that.`));
  // His numbers have been given.
  const said = star ? (dayOf(m, star).match(/\d{2,}/g) ?? []) : [];
  turns.push(...closes.filter((c) => !(c.who === 1 && star && c.text.includes(star.last) && said.some((n) => c.text.includes(n)))));
  const after = (x: Side, w: number) => `${x.wins + w} and ${x.losses + 1 - w}${x.ties ? ` and ${x.ties}` : ""}`;
  if (desk.title)
    turns.push(
      C(t.say("title-lost", [`You feel for ${lost.city}. You win all those games to get here, and it's the quietest locker room in the world tonight.`, `And over there is ${lost.city}, watching somebody else's party. That'll stay with them all summer.`]), 0.3),
      P(t.say("title-party", [`And here comes the confetti. There's a trophy on its way out to midfield, for ${won.city}.`, `The ${won.name} are all over this field. They've waited a long time to do that.`]), 0.6),
      C(t.say("title-won-c", [`They earned every bit of it. Nobody can ever take this one back from them, Al.`, `Every one of those guys was told no by somebody. Tonight they're champions.`]), 0.5),
    );
  else if (desk.playoffs) turns.push(P(`${won.city} moves on. ${lost.city} goes home.`));
  else turns.push(P(`${won.city} is ${after(won, 1)}. ${lost.city} falls to ${after(lost, 0)}.`));
  return [...turns, ...bye];
}
