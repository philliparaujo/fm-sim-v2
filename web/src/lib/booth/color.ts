// The analysis: what Claude Collinsworth might say after a play. A list of
// ideas is drawn up (why it worked, whose fault it was, what it does to
// somebody's day), each with a score for how much it's worth hearing, and
// the director (`booth`) takes the best one there's room for before the
// next thing worth watching. Ideas are often exchanges: Michaels needles
// him, asks, or has the last word. Patterns over the whole game are in
// `insights`, and the stories that run through it in `threads`.
//
// Who they are. Collinsworth is an enthusiast: he loves linemen, hates a
// bad angle, thinks out loud, and trusts his model more than he should.
// Michaels is dry, has seen it all, and keeps one eye on the number.
//
// An idea's `key` is used once a game, or again after `again` plays. Every
// number comes from the scorebook or the research desk.

import type { Decision } from "../sim";
import { drives, isTry, swings, unanswered, type NoteKind } from "./book.ts";
import { decisions } from "./coach.ts";
import { accuracy, blocking, tricks } from "./craft.ts";
import { groupOf, type Man, type Side } from "./desk.ts";
import { insights } from "./insights.ts";
import { LAB, chance, onFile, percent, tracked, worth } from "./lab.ts";
import type { Moment } from "./moment.ts";
import { covers, half } from "./odds.ts";
import { type PhraseBook, an, count, his, list, ordinal, round, some, times, upper, yards, type Who } from "./words.ts";

export type Turn = { who: Who; text: string; energy?: number };
export type Idea = { key: string; score: number; /** Plays until it can be said again (never, if unset). */ again?: number; /** All of it or none: it's only good with its end. */ whole?: boolean; /** What it says of a man's day, for him to be held to. */ tone?: { id: number; good: boolean }; make: () => Turn[] };

const C = (text: string, energy = 0.35): Turn => ({ who: 1, text, energy });
const P = (text: string, energy = 0.25): Turn => ({ who: 0, text, energy });

/** A mismatch worth pointing at, in OVR. */
const MISMATCH = 11;
/** A tip the color man gave before the snap, to be held to after it. */
export type Tip = { kind: "match"; receiver: number; defender: number } | { kind: "run" | "pass" };

const POSITION: Record<string, string> = { QB: "quarterback", RB: "running back", WR: "receiver", TE: "tight end", OL: "lineman", DL: "pass rusher", LB: "linebacker", CB: "corner", S: "safety", K: "kicker", P: "punter" };
export const jobOf = (m: Man): string => POSITION[m.group] ?? "player";
/** More than one of them. */
export const jobsOf = (m: Man): string => jobOf(m).replace(/y$/, "ie") + "s";

/** What each defense was trying to do, for the man explaining how it got beaten. */
const SHELLS: Record<string, string> = {
  "Cover 0": "They had nobody deep. Nobody! Everybody's man to man and they're sending the house. If you're going to do that, you'd better get there",
  "Cover 1": "It's man to man with one safety in the middle, and he can't be on both sides of the field",
  "Cover 2": "Two safeties deep, and the hole's always right between them",
  "Cover 2 Man": "It's man underneath with two safeties on top, and that's supposed to be the safe call",
  "Cover 3": "Three guys across the back, and there's a seam on either side of the middle one",
  "Cover 4": "They had four men across the back to stop exactly that, and it still didn't help",
  "Cover 6": "Half the field's playing one coverage and half's playing another, and he threw it right where they meet",
  "Tampa 2": "That middle linebacker is supposed to run all the way down the seam with him, and that is a long way to ask a big man to run",
  "Fire Zone": "They brought five and dropped a lineman into coverage. When it works you look like a genius",
  "Cover 3 Cloud": "The corner squats on the short stuff there, so somebody has to get over the top behind him, and nobody did",
  "Cover 8": "It's a different coverage on each side, and that's a lot of talking to get done before the snap",
  "Cover 2 Invert": "The corners bail out and the safeties come down. It's all a disguise, and he wasn't fooled",
  "Drop 8": "They rushed three! They had eight men back there, and somebody still got loose",
  "Safety Blitz": "They sent a safety, so there's nobody home behind it. He saw it before the snap",
  "Cover 2 Fire": "They brought a linebacker with two deep behind him, and the ball went right where he left",
  "Cover 1 Bracket": "They put two men on the best receiver, and that means somebody else is all alone. He found him",
};

/** Season totals people stop for. */
export const SEASON_MARKS: [string, number, string][] = [
  ["pass_yards", 4000, "passing yards"],
  ["pass_yards", 3000, "passing yards"],
  ["pass_tds", 30, "touchdown passes"],
  ["pass_tds", 20, "touchdown passes"],
  ["rush_yards", 1500, "rushing yards"],
  ["rush_yards", 1000, "rushing yards"],
  ["rush_tds", 10, "rushing touchdowns"],
  ["receiving_yards", 1500, "receiving yards"],
  ["receiving_yards", 1000, "receiving yards"],
  ["receiving_tds", 10, "touchdown catches"],
  ["sacks", 15, "sacks"],
  ["sacks", 10, "sacks"],
];
/** And a day's. */
const GAME_MARKS: [string, number, string][] = [
  ["pass_yards", 400, "passing yards"],
  ["pass_yards", 300, "passing yards"],
  ["rush_yards", 200, "rushing yards"],
  ["rush_yards", 150, "rushing yards"],
  ["rush_yards", 100, "rushing yards"],
  ["receiving_yards", 200, "receiving yards"],
  ["receiving_yards", 150, "receiving yards"],
  ["receiving_yards", 100, "receiving yards"],
];

/** The stat a position is ranked by, as it's said. */
const MAIN_STAT: Record<string, [string, string][]> = {
  QB: [["pass_yards", "passing"], ["pass_tds", "touchdown passes"]],
  RB: [["rush_yards", "rushing"], ["rush_tds", "rushing touchdowns"]],
  WR: [["receiving_yards", "receiving"], ["receiving_tds", "touchdown catches"]],
  TE: [["receiving_yards", "receiving"]],
  DL: [["sacks", "sacks"]],
  LB: [["tackles", "tackles"], ["sacks", "sacks"]],
  CB: [["interceptions", "interceptions"]],
  S: [["interceptions", "interceptions"]],
};

const isPass = (m: Moment) => m.result?.kind === "Pass" && !m.result.scramble;
/** Michaels says one thing, and Collinsworth answers that. */
export const talk = ([a, b]: [string, string]): Turn[] => [P(a), C(b, 0.45)];
/** "An 86-overall receiver". */
const grade = (p: Man): string => `${an(p.ovr)}-overall ${jobOf(p)}`;

/** Something worth knowing about a man who just made a play. */
export function profile(m: Moment, p: Man): Idea[] {
  const t = m.talk;
  const ideas: Idea[] = [];
  const name = m.nm(p);
  const job = jobOf(p);
  const team = m.side(m.desk.sides[0].id === p.team ? 0 : 1);
  const late = m.desk.week >= 4 || m.desk.playoffs;
  for (const [stat, label] of MAIN_STAT[p.group] ?? []) {
    const rank = m.seasonRank(p.id, stat);
    if (!late || round(m.season(p.id, stat)) < 2 || rank === 0 || rank > 3) continue;
    ideas.push({
      key: `rank:${p.id}`,
      score: rank === 1 ? 62 : 50,
      tone: { id: p.id, good: true },
      make: () =>
        rank === 1
          ? [P(t.say("leader", [`${name} leads the league in ${label}, by the way.`, `Nobody has more ${label === "passing" || label === "rushing" || label === "receiving" ? `${label} yards` : label} this season than ${name}.`])), C(t.say("leader-c", [`And it doesn't feel like a fluke, does it? He's just better at this than everybody else.`, `Everybody knows it, too. Every game plan starts with him, and he still gets his.`, `You watch him in warmups and you think, all right, that one's different.`]))]
          : [C(t.say("rank", [`${name} is ${ordinal(rank)} in the league in ${label}, and I don't think anybody outside ${team.city} could pick him out of a lineup.`, `${name} is having a big year, Al. ${upper(ordinal(rank))} in the league in ${label}. Somebody should be making more noise about that.`]))],
    });
  }
  if (p.pct >= 90 && (m.result?.yards ?? 0) >= 8)
    ideas.push({
      key: `elite:${p.id}`,
      score: 50 + (p.pct - 90),
      make: () => [
        C(
          t.say("elite", [
            `Now here's a guy. If you were starting a team tomorrow and you needed a ${job}, ${p.name} is on a very short list.`,
            `I could watch ${name} all night. He's the same on the boring downs as he is on the big ones, and that's what separates them.`,
            `You know what I love about ${name}? There's no wasted movement. Everything he does has a reason.`,
            `There are maybe ${count(Math.max(2, Math.round((100 - p.pct) / 2)))} or ${count(Math.max(2, Math.round((100 - p.pct) / 2)) + 1)} ${jobsOf(p)} in this league who make that play look as easy as ${name} just did.`,
            `*If you asked me to generate the perfect ${job}, I'd just hand you a picture of ${p.name}.`,
          ]),
          0.45,
        ),
        ...(t.chance(0.35) ? [P(t.say("elite-al", [`So you like him.`, `I'm sensing you're a fan.`, `Should I leave you two alone?`]))] : []),
      ],
    });
  if (p.traits.length)
    ideas.push({
      key: `trait:${p.id}`,
      score: 34 + (p.traits[0][1] - 78) * 0.9,
      make: () => [
        C(
          t.say("trait", [
            `What sets ${name} apart is the ${p.traits[0][0]}. You can coach a lot of things. You can't coach that.`,
            `When you turn on the tape on ${name}, the ${p.traits[0][0]} jumps right out at you. Everything else, you work on. That, you're born with.`,
            `Ask anybody in ${team.city} about ${name}, and the first thing you hear about is the ${p.traits[0][0]}.`,
          ]),
        ),
      ],
    });
  const r = p.drafted?.round ?? 0;
  if (p.drafted && (r === 1 || (r >= 5 && p.ovr >= 70)))
    ideas.push({
      key: `draft:${p.id}`,
      score: r === 1 ? 46 : 60,
      make: () =>
        r === 1
          ? [C(t.say("first-round", [`That's why you use the ${ordinal(p.drafted!.pick)} pick on a guy like ${name}. You don't get many chances at one.`, `You take somebody in the first round, and you hold your breath. I think ${team.city} can breathe.`]), 0.45)]
          : [C(t.say("late-round", [`And that's a ${ordinal(r)}-round pick, Al! ${upper(ordinal(r))} round! Every team in this league passed on him, over and over.`, `Somebody found ${name} in the ${ordinal(r)} round. I hope that scout got a raise.`]), 0.5), ...talk(t.pair("late-pair", [[`Everybody had the same information.`, `Everybody misses one, Al.`], [`What did your model say about him?`, `We don't need to get into that.`]]))],
    });
  const last = m.desk.lastGame(p.id);
  const was = last ? lastWeek(p, last) : "";
  if (was) ideas.push({ key: `last:${p.id}`, score: 46, make: () => [C(t.say("last", [`${name} had ${was} last time out. You'd think somebody would have a plan for him.`, `${name} is coming off ${was} the last time out.`]))] });
  if (m.desk.honored.has(p.id)) ideas.push({ key: `honor:${p.id}`, score: 58, make: () => [P(t.say("honor", [`Player of the Week in this league last week, ${p.name}.`, `${p.name} was the Player of the Week a week ago.`])), C(t.say("honor-c", [`And nobody had to argue about it, either.`, `He's off to a pretty good start on another one.`]))] });
  return ideas;
}

/** A big last game in a few words, or "". */
export function lastWeek(p: Man, l: Record<string, number>): string {
  const v = (k: string) => round(l[k] ?? 0);
  if (p.group === "QB" && v("pass_yards") >= 280) return `${v("pass_yards")} yards${v("pass_tds") ? ` and ${some(v("pass_tds"), "touchdown")}` : " through the air"}`;
  if (v("rush_yards") >= 100 && p.group === "RB") return `${v("rush_yards")} yards on the ground`;
  if (v("receiving_yards") >= 90) return `${some(v("receptions"), "catch", "catches")} for ${v("receiving_yards")} yards`;
  if (v("sacks") >= 2) return `${count(v("sacks"))} sacks`;
  if (v("interceptions") >= 2) return `${count(v("interceptions"))} interceptions`;
  return "";
}

/** His day so far, in what people keep count of: "212 yards and two touchdowns", "six catches, 84 yards". */
export function dayOf(m: Moment, p: Man): string {
  const v = (k: string) => round(m.stat(p.id, k));
  const tds = (n: number) => (n ? [n === 1 ? "a touchdown" : some(n, "touchdown")] : []);
  const ints = (n: number) => (n === 1 ? "an interception" : some(n, "interception"));
  if (p.group === "QB" && v("pass_attempts")) {
    const [good, bad] = [v("pass_tds"), v("interceptions_thrown")];
    return `${list([yards(v("pass_yards")), ...tds(good)])}${bad ? `, with ${ints(bad)}` : good ? "" : " through the air"}`;
  }
  const [caught, ran] = [v("receiving_yards"), v("rush_yards")];
  // However he scored them.
  const all = v("receiving_tds") + v("rush_tds");
  if (ran >= 20 && caught >= 20) return list([`${yards(ran)} on the ground`, `${caught} more through the air`, ...tds(all)]);
  if (v("receptions") && caught >= ran) return list([some(v("receptions"), "catch", "catches"), yards(caught), ...tds(all)]);
  if (v("rushes")) return `${yards(ran)} on the ground${all ? `, and ${tds(all)[0]}` : ""}`;
  const d = [v("sacks") && some(v("sacks"), "sack"), v("interceptions") && ints(v("interceptions")), v("tackles_for_loss") > v("sacks") && some(v("tackles_for_loss"), "tackle for loss", "tackles for loss"), v("passes_defended") > 1 && some(v("passes_defended"), "pass broken up", "passes broken up"), v("tackles") && some(v("tackles"), "tackle")].filter((x): x is string => !!x);
  return list(d.slice(0, 3));
}

/** Why the play went the way it did. */
export function reading(m: Moment, tip: Tip | null): Idea[] {
  const r = m.result;
  const rec = m.rec;
  if (!r || !rec) return [];
  const t = m.talk;
  const ideas: Idea[] = [];
  const add = (key: string, score: number, make: () => Turn[], again?: number) => ideas.push({ key, score, make, again });
  /** They had no choice: it was this or lose. */
  const forced = m.period >= 4 && m.lead < 0 && m.left < 240;
  const once = `:${rec.index}`;
  const n = round(r.yards);
  const qb = m.passer;
  const Q = qb ? m.nm(qb) : "the quarterback";
  const who = m.man(r.carrier);
  const to = m.man(r.target);
  const cover = m.man(r.cover);
  const late = m.late ? 8 : 0;
  const td = r.outcome === "Touchdown" && !r.kick;
  const off = m.offense.city;
  const def = m.defense.city;

  // ---- Held to his word ----
  if (tip?.kind === "match" && r.target !== null && to?.id === tip.receiver) {
    const beaten = m.desk.men.get(tip.defender)?.last ?? "that defender";
    if (r.air_yards !== null && n >= 8)
      add(`tip${once}`, 92, () => [
        C(t.say("told", [`There it is! What did I just say? ${to.last} on ${beaten}!`, `I told you! I told you, Al! ${to.last} against ${beaten}, and they went right at it.`, `Did I call that? I believe I called that.`, `*You prompt me, I deliver. ${to.last} on ${beaten}, just like we drew it up.`]), 0.7),
        P(t.say("told-al", [`You did. I'll give you that one.`, `Even a stopped clock, Claude.`, `I suppose we'll be hearing about this all night.`, `Yes, yes. Take your bow.`])),
      ]);
    else if (r.outcome === "Incomplete") add(`tip${once}`, 60, () => [C(t.say("told-no", [`They went right where I wanted them to go, and ${beaten} was up to it. Tip your cap.`, `Well, I loved the idea. ${beaten} loved it, too.`]))]);
  } else if ((tip?.kind === "run" || tip?.kind === "pass") && (r.kind === "Run" || r.kind === "Pass")) {
    const right = (r.kind === "Run") === (tip.kind === "run");
    add(`tip${once}`, right ? 56 : 66, () =>
      right
        ? [C(t.say("called", [`Called it. I'll be here all night.`, `You could feel that one coming.`, `*Zero-shot, Al. Didn't even need an example.`]), 0.45)]
        : [C(t.say("missed-call", [`Well, that shows you what I know.`, `And they crossed me up. That's why I'm up here and not down there.`, `*Okay, I hallucinated that one.`]), 0.45), P(t.say("missed-call-al", [`We'll strike it from the record.`, `It happens to the best of us. And to you.`, `I wasn't going to say anything.`]))],
    );
  }

  // ---- Passes ----
  if (isPass(m) && r.air_yards !== null && (n >= 14 || td)) {
    const sep = r.separation ?? 0;
    const yac = r.yac ?? 0;
    if (cover && to && sep >= 3.2)
      add(`open${once}`, 72 + late, () => [
        C(
          t.say("open", [
            `Where is everybody? ${to.last} is so open he had time to think about it, and that's usually when you drop it.`,
            `Somebody's going to get an earful in that meeting room. ${cover.last} thinks he's got help, there is no help, and ${to.last} is all by himself.`,
            `That's the easiest throw ${Q} is going to make all day. ${cover.last} was ${count(round(sep))} yards away. I could've hit him.`,
            `Watch ${cover.last} here. One bad step, that's all it is, and in this league one bad step is all the room ${to.last} needs.`,
            `You can't let ${to.last} run free like that. He's not going to miss it, and ${Q} isn't going to miss him.`,
            `*${cover.last} just ran out of context on that one. ${to.last} went right out of his window.`,
          ]),
          0.5,
        ),
      ]);
    else if (cover && to && sep < 1.4)
      add(`tight${once}`, 76 + late, () => [
        C(
          t.say("tight", [
            `${cover.last} did everything you're supposed to do on that one. Sometimes the other guy's just better.`,
            `What more do you want from ${cover.last}? He's in his jersey! ${to.last} just went and took it away from him.`,
            `There is about a shoebox to throw that into, and ${Q} put it in the shoebox.`,
            `I don't know if you throw that ball. I really don't. But if you've got ${to.last}, maybe you do.`,
          ]),
          0.55,
        ),
        ...(t.chance(0.3) ? talk(t.pair("tight-pair", [[`You'd have been all over him if it's picked.`, `Oh, absolutely I would.`], [`Results-based analysis, Claude?`, `It's the only kind I do.`]])) : []),
      ]);
    if (cover && to && to.ovr - cover.ovr >= MISMATCH)
      add(`mismatch:${to.id}:${cover.id}`, 75, () => [
        C(
          t.say("mismatch", [
            `You cannot leave ${cover.last} out there by himself on ${to.last}. ${LAB} grades one of them at ${to.ovr} and the other at ${cover.ovr}, and ${off} can count.`,
            `They went hunting for that one. They found ${cover.last}, they put ${to.last} on him, and everybody in the building could see what was coming next.`,
            `If I'm ${def}, somebody is helping ${cover.last} on the next one, because they are going right back there.`,
          ]),
          0.45,
        ),
      ]);
    if (to && yac >= 14)
      add(`yac${once}`, 66 + late, () => [
        C(
          (r.air_yards! <= 4
            ? t.say("yac-short", [`That's a nothing throw! It's a long handoff! And ${to.last} turns it into ${n}.`, `You draw that up to get five. ${to.last} decided he wanted ${n}.`])
            : t.say("yac", [`The throw's fine. It's what ${to.last} does after that. He catches it, and he's already thinking about the next guy.`, `${yac > n / 2 ? "More than half" : "A lot"} of that is just ${to.last} being a football player with the ball in his hands.`, `Somebody has to get ${to.last} on the ground! That should've been ${round(r.air_yards!)} yards.`])) + brokenTail(m, to),
          0.5,
        ),
      ]);
    if (qb && (r.time_to_throw ?? 0) >= 3.2)
      add(`time${once}`, 58, () => [
        C(t.say("time", [`Can we talk about the big guys up front? ${Q} had all day. He could've ordered lunch back there.`, `Give any quarterback in this league ${r.time_to_throw!.toFixed(1)} seconds, and he's going to hurt you. That's on the rush.`, `Nobody laid a finger on ${Q}. Show me the linemen, Al. Nobody ever shows the linemen.`])),
        ...(t.chance(0.3) ? [P(t.say("time-al", [`You and your offensive linemen.`, `I knew we'd get to the linemen eventually.`])), C(t.say("time-c", [`Somebody has to love them.`, `They're the whole game!`]), 0.45)] : []),
      ]);
    if (qb && r.pressure !== null) add(`poise${once}`, 62, () => [C(t.say("poise", [`${Q} knows he's going to get hit. He knows it! And he stands in there and throws it anyway. That's what they pay them for.`, `You can't see it on the stat sheet, but that's the throw of a grown man. ${Q} had somebody right in his face.`, `The pressure's there, and ${his(Q)} eyes never come down. That's the whole position right there.`]))]);
    add(`shell${once}`, r.air_yards >= 18 ? 58 : 44, () => [C(shellLine(m))]);
  }
  if (r.outcome === "Incomplete" && !r.throwaway && to) {
    const drop = m.has("Drop") && m.man(m.last("Drop")?.player)?.id === to.id;
    if (drop) {
      const before = m.book.recall(to.id, "drop", rec.index).length;
      const season = (to.season?.drops ?? 0) + m.stat(to.id, "drops");
      add(`drop${once}`, 66 + late + 12 * before, () => [
        C(
          before
            ? t.say("drop-again", [`That's ${times(before + 1)} now for ${to.last}! You can't keep going to him if he's not going to catch it.`, `${to.last} is fighting it. That's ${times(before + 1)} now. You can see him trying to catch it before it gets there.`])
            : t.say("drop", [`${to.last} is running before he has it. Every receivers coach in America just yelled at his television.`, `${to.last} just dropped it. ${Q} couldn't have walked up and handed it to him any better than that.`, `You've got to have that. I don't care how hard it's thrown, if it hits you in the hands, you've got to have it.${season >= 4 ? ` And that's been a problem for ${to.last} this year.` : ""}`, `*${to.last} had it, and failed to retain it. I know the feeling.`]),
          0.45,
        ),
      ]);
    }
    const by = m.man(m.last("Breakup")?.player ?? m.last("PunchOut")?.player ?? m.last("Batted")?.player);
    if (by && !drop) {
      const pds = m.stat(by.id, "passes_defended");
      add(`breakup${once}`, 50 + 8 * Math.min(3, pds) + late, () => [
        C(
          pds >= 2
            ? t.say("breakup-more", [`That's ${count(pds)} ${by.last} has gotten his hands on. Maybe stop throwing over there?`, `${by.last} again! They keep testing him, and he keeps handing the test back.`, `I think ${by.last} is in their huddle, Al.`])
            : t.say("breakup", [`Look how patient ${by.last} is. He doesn't panic, he doesn't grab, he waits for the hands to go up and then he goes and gets it.`, `${by.last} knew. He saw the route, he sat on it, and he just about had himself a pick.`, `That's a beautiful play by ${by.last}. It's going to go down as an incompletion, and nobody's going to remember it but his mother and me.`]),
          0.45,
        ),
      ]);
    }
    const placed = String(m.last("Throw")?.placement ?? "");
    if (!drop && !by && qb && ["overthrown", "underthrown", "high", "low", "wide", "behind"].includes(placed))
      add(`placed${once}`, ((r.separation ?? 0) > 2.5 ? 54 : 40) + late, () => [
        C(
          r.pressure !== null
            ? t.say("rushed", [`That's what a pass rush does. It's not always a sack. Sometimes it's just enough to make the ball come out wrong.`, `He never got his feet under him. You throw with your feet, people forget that.`])
            : (r.separation ?? 0) > 2.5
              ? t.say("off-open", [`Oh, he had him! ${to.last} had his man beat, and ${Q} just missed him. He'll see that one tonight when he closes his eyes.`, `That's the one you want back. ${to.last} is open, the protection's good, and you just miss it.`])
              : t.say("off", [`I don't think he and ${to.last} were reading the same book there.`, `There wasn't much there to begin with, and the throw didn't help.`, `*A little too much temperature on that throw.`]),
        ),
      ]);
  }
  if (r.throwaway && qb) add(`away${once}`, 36, () => [C(t.say("smart", [`That's a grown-up play. You take nothing, and you get to try again.`, `There's nobody open, so don't invent something. Young quarterbacks never believe that.`]))]);
  if (r.outcome === "Interception") {
    const by = m.man(m.last("Interception")?.player);
    const B = by?.last ?? "the defender";
    const open = Number(m.last("Throw")?.open ?? 1);
    const picks = qb ? m.stat(qb.id, "interceptions_thrown") : 0;
    add(`int${once}`, 95, () => [
      C(
        r.pressure !== null
          ? t.say("int-rush", [`That starts up front! ${Q} has somebody in his lap, he throws it where he hopes his guy is, and ${B} says thank you very much.`, `You can't throw that with a man hanging on you. Eat it! Take the sack! You get to punt, and you live.`])
          : open < 0.3
            ? t.say("int-force", [`What did ${Q} see there? ${to?.last ?? "His man"} was covered when he let it go, and ${B} was just sitting there.`, `That was never there, Al. That was never, ever there.`, `${Q} had his mind made up before the snap. He was going to throw that to ${to?.last ?? "his man"}, and it didn't matter who was standing there.`, `*That's a hallucination. ${Q} was very confident about a receiver who was not available.`])
            : t.say("int-read", [`Give ${B} all the credit in the world. He baits him! He makes it look open, and the second the ball comes out, he's gone.`, `${B} was moving before the ball was. That's film. That's a guy who did his homework on a Tuesday night.`]),
        0.65,
      ),
      ...(picks >= 2 && qb ? [P(t.say("picks", [`And that's ${count(picks)} now for ${qb.last}.`, `${qb.last} has thrown ${count(picks)} of them, and the day isn't over.`])), C(t.say("picks-c", [`You have to go sit next to him on that bench. Don't say anything. Just sit there.`, `And now it's in his head. You watch, the next one's going to come out a tick late.`]))] : []),
    ]);
  }
  if (r.outcome === "Sack") {
    const sack = m.last("Sack");
    const by = m.man(sack?.by);
    const beat = m.events.filter((e) => e.type === "BeatBlock" && e.rusher === sack?.by).at(-1);
    const on = m.man(beat?.blocker);
    const held = r.ticks / 30;
    const mine = by ? m.stat(by.id, "sacks") : 0;
    const all = m.after?.stats[m.o].sacks ?? 0;
    if (by && beat && on)
      add(`sack${once}`, 74 + late, () => [
        C(
          t.say("beat", [
            !/bull/.test(String(beat.using)) && `Watch the hands. Watch ${by.last}'s hands! It's the ${beat.using}, and ${on.last} is blocking somebody who isn't there anymore.`,
            `${on.last} is going to see that ${beat.using} in his sleep.`,
            `That's just a whipping, Al. ${by.last} hit him with the ${beat.using}, and ${on.last} never got a hand on him.`,
            /bull/.test(String(beat.using)) && `${by.last} just walks ${on.last} right back into the quarterback's lap. That's the bull rush, and there's no trick to it.`,
            `${by.last} set that up. You sell him one thing, and you go to the ${beat.using}.`,
          ]) + (by.ovr - on.ovr >= MISMATCH ? t.say("beat-gap", [` So get him some help!`, ` You can't ask ${on.last} to do that alone.`]) : ""),
          0.55,
        ),
      ]);
    if (held >= 4.2 && qb) add(`held${once}`, 72, () => [C(t.say("coverage-sack", [`Don't blame the line for that one. ${Q} had the ball for ${held.toFixed(1)} seconds! There's nobody open, so throw it to the popcorn guy.`, `You have to get rid of it! I'm yelling, and he can't hear me. ${held.toFixed(1)} seconds is an eternity back there.`]), 0.5)]);
    if (r.pass_rushers >= 6) add(`blitz${once}`, 74, () => [C(t.say("blitz", [`They brought ${count(r.pass_rushers)}! You've got five guys blocking. Do the math.`, `That's the house! ${upper(count(r.pass_rushers))} men! If ${Q} gets that ball out, it's a touchdown. He didn't.`]), 0.55)]);
    if (by && mine >= 2) add(`sacks:${by.id}:${mine}`, 85, () => [C(t.say("sacks", [`That's ${count(mine)} for ${by.last}! He is living back there. He's getting his mail delivered.`, `${upper(count(mine))} now! Put two men on him, put three men on him, put the mascot on him, I don't care.`]), 0.6), ...(t.chance(0.5) ? [P(t.say("sacks-al", [`The mascot might hold up better.`, `They've tried one. One isn't working.`]))] : [])]);
    if (all >= 4 && all % 2 === 0) add(`allowed:${m.o}:${all}`, 66 + 3 * all, () => [C(t.say("sacked", [m.lead <= -10 && `${upper(count(all))} sacks. At some point it stops being about the scoreboard and it starts being about getting ${Q} home in one piece.`, `That's ${count(all)} times now they've put ${Q} on the ground. You can see him feeling it before it gets there now.`, m.lead > -10 && `${upper(count(all))} sacks for ${def}. ${off} has to find somebody who can slow that down.`]))]);
  }

  // ---- Runs ----
  if ((r.kind === "Run" || r.scramble) && r.outcome !== "FumbleLost" && who) {
    const before = Math.max(0, round(r.contact_x ?? 0));
    const broke = m.broken.length;
    if (n >= 10 || td) {
      if (broke >= 2) add(`broke${once}`, 77 + late, () => [C(t.say("broke", [`How many guys had ${who.last}? One, two${broke >= 3 ? ", three" : ""}... That's not scheme. That's just a man who doesn't want to go down.`, `Nobody wants to tackle ${who.last}. I wouldn't want to tackle ${who.last}.`, `That's bad tackling, and it's a great runner, and you need both of them to get a run like that.`]), 0.55)]);
      if (before >= 6 && !r.scramble) add(`hole${once}`, 68 + late, () => [C(t.say("hole", [`Oh, look at that hole! ${before} yards before anybody even breathes on ${who.last}. Those are the guys I want to talk to after the game.`, `You and I could've run through there, Al. Well, you could've.`, `That's five big men all doing the right thing at the same time. It's the prettiest thing in football, and nobody ever claps for it.`, `${who.last} owes those guys a steak dinner. Each.`]), 0.5)]);
      if (r.scramble) add(`scr${once}`, 64 + late, () => [C(t.say("scr", [`This is what makes you crazy as a defense. You cover everybody! Everybody's covered! And he just runs.`, `There's no coverage for that. You win the down, and he takes it back with his legs.`]), 0.45)]);
      if (broke < 2 && before < 6 && n >= 6) add(`run${once}`, 50 + late, () => [C(t.say("run", [`There wasn't a lot there when ${who.last} got it. He had to wait, and wait, and then it opened.`, `That's patience. Young backs want to get there right now. ${who.last} lets it come to him.`]), 0.4)]);
    } else if (n <= 0 && r.kind === "Run") {
      const shed = m.events.find((e) => e.type === "Shed");
      const by = m.man(shed?.player);
      const on = m.man(shed?.blocker);
      if (by && on) add(`shed${once}`, 50 + late, () => [C(t.say("shed", [`${by.last} just threw ${on.last} out of the club.`, `That play's dead the second ${by.last} gets off that block. ${who.last} never had a chance.`, `I want you to watch ${by.last}, not the ball. He tosses ${on.last} like a bag of laundry.`]), 0.45)]);
    }
  }

  if (r.outcome === "Safety" && !r.kick)
    add(`safety${once}`, 96, () => [C(t.say("safety-c", [`That's the worst play in football. You lose two points, and then you have to kick them the ball.`, `You can't let it happen back there. Throw it away, fall forward, do anything. ${def} gets two points and the ball.`, `When you're that close to your own goal line, everybody knows what's coming, and ${def} just came and got it.`]), 0.6)]);

  // ---- Turnovers ----
  if (r.outcome === "FumbleLost" && !r.kick) {
    const lost = m.man(m.last("Fumble")?.carrier);
    const by = m.man(m.last("Fumble")?.by);
    const before = lost ? m.book.recall(lost.id, "fumble", rec.index).length : 0;
    if (lost)
      add(`fum${once}`, 92, () => [
        C(
          before
            ? t.say("fum-again", [`That's ${count(before + 1)} ${lost.last} has put on the ground. You can't put him back out there. I'm sorry, you just can't.`])
            : t.say("fum", [`High and tight! They teach you that when you're eight years old!`, `${lost.last} has to know somebody's coming for that. Two hands on it, get on the ground, and live to play the next one.`, `You can do everything right for fifty snaps, and nobody remembers it after that. ${lost.last} will.`, `${by?.last ?? "The defender"} isn't even trying to tackle ${lost.last}. He's going right for the football, and there it is.`, Number(m.last("Fumble")?.x ?? 0) > m.info.los_x + 2 && `${lost.last} is fighting for one more yard, and that's how it happens. It's always the extra yard.`, `*He had it, and then it was just deallocated.`]),
          0.6,
        ),
      ]);
  }
  if (rec.turnover && !r.kick) {
    const gave = giveaways(m, m.o);
    const took = giveaways(m, m.d);
    if (gave >= 3 && gave - took >= 2) add(`margin:${m.o}:${gave}`, 80, () => [C(t.say("margin", [`${upper(count(gave))} giveaways. I can't help you. Nobody can help you. You don't win football games giving it away ${times(gave)}.`, `Forget the coverages, forget all of it. They've handed it over ${times(gave)}. That's the whole story.`]), 0.5)]);
  }

  // ---- Kicks ----
  if (r.kick?.kind === "FieldGoal") {
    const k = m.man(11);
    const made = r.kick.outcome === "Good";
    if (k && (made ? r.kick.distance >= 50 : true))
      add(`fg${once}`, made ? 60 + late : 68 + late, () => [C(made ? t.say("fg-long", [m.period < 4 && `Do you know what that does to a play caller? You get to midfield, and you're already thinking points.`, `That would have been good from the parking lot.`]) : r.kick!.outcome === "Blocked" ? `Somebody got through there clean, and that's a phone call nobody wants to get on Monday.` : t.say("fg-miss", [`Don't look at the kicker. Nobody look at the kicker.`, `You drive all that way, you do all that work, and you've got nothing to show for it. That'll take the air out of you.`, `*Right model, wrong output. Just a hair off.`]), 0.4)]);
  }
  if (r.kick && r.kick.outcome === "Returned" && r.kick.return_yards >= 35 && who) add(`ret${once}`, 66, () => [C(t.say("ret-c", [`One crease, that's all ${who.last} needs.`, `Somebody didn't stay in his lane. You lose your lane on ${who.last}, and he's gone.`]) + brokenTail(m, who), 0.5)]);

  // ---- The decision ----
  // (He has more to say about it in `coach` when the numbers were against it.)
  const edge = m.fourth ? m.fourth.go - Math.max(m.fourth.punt, m.fourth.field_goal ?? -99) : 0;
  if (m.downs?.down === 4 && !r.kick && !rec.turnover && (r.kind === "Run" || r.kind === "Pass") && edge > -0.3)
    add(`go${once}`, 80 + late, () =>
      rec.converted
        ? [C(forced ? t.say("went-had", [`They had to have it, and they got it.${m.left > 60 * Math.ceil(-m.lead / 8) ? " That's the season, some years." : ""}`, m.left > 60 * Math.ceil(-m.lead / 8) && `There was no choice there. And now they're still alive.`]) : t.say("went", [`I love it! You know what that tells your offense? It tells them you believe them.`, `And if ${off} doesn't get that, we're up here roasting the coach. That's the job.`, `That takes some nerve. ${off} ${m.offense.aggression > 0.6 ? "has been doing that all year, and it's why people hate playing them" : m.book.log.some((x) => x.index < rec.index && x.team === m.o && x.downs?.down === 4 && !/punt|field goal/i.test(`${x.play} ${x.kind} ${x.text}`)) ? "has decided that's who they are today" : "doesn't do that much, and maybe that's why it worked"}.`]), 0.55)]
        : forced
          ? [C(t.say("went-had-no", [Math.abs(m.lead) <= 16 && `You have to go there. There's no decision to make. You need the play, and they didn't get the play.`, `Nobody's going to question the call. They were out of choices.`]), 0.5)]
          : [C(t.say("went-no", [`I still like the call. I hated the play, but I like the call.`, `Well, that's the risk. You get it, the coach is a genius. You don't, and we all write the story.`, edge > 0.1 && `*The model said go. The model doesn't have to answer the questions on Monday.`]), 0.5), ...(t.chance(0.5) ? [P(t.say("went-al", [`Spoken like a man who doesn't have to do the press conference.`, `The people who wanted the field goal are not loving the call.`]))] : [])],
    );
  return [...ideas, ...tricks(m), ...decisions(m)];
}

const giveaways = (m: Moment, team: number): number => {
  const s = (m.after ?? m.before).stats[team];
  return s.interceptions + s.fumbles_lost;
};

function brokenTail(m: Moment, who: Man): string {
  const broke = m.broken.length;
  return broke >= 2 ? m.talk.say("tail", [` ${upper(count(broke))} guys missed him.`, ` And ${who.last} left ${count(broke)} men on the ground doing it.`]) : "";
}

/** What the defense was in, and how the play met it. */
function shellLine(m: Moment): string {
  const label = m.info.coverage.split(",")[0];
  const about = SHELLS[label];
  return about ? `${about}.` : "";
}

/** What the game has turned into: the day's numbers, drives, runs of points, the season. */
export function trends(m: Moment): Idea[] {
  const t = m.talk;
  const ideas: Idea[] = [...insights(m), ...tracked(m), ...onFile(m), ...accuracy(m), ...blocking(m)];
  const add = (key: string, score: number, make: () => Turn[], again?: number) => ideas.push({ key, score, make, again });
  const r = m.result;
  const rec = m.rec;
  const box = m.after ?? m.before;
  const log = m.book.log;
  const [o, d] = [m.o, m.d];
  const off = m.offense;
  const def = m.defense;
  const mine = box.stats[o];
  const score = rec?.score ?? m.info.score;
  const second = m.period >= 3;
  /** The last idea was about a man's day, and it was a good one (or wasn't). */
  const tone = (id: number, good: boolean) => Object.assign(ideas.at(-1)!, { tone: { id, good } });

  // ---- Milestones: the play took him past one ----
  if (r && m.after) {
    for (const l of m.after.players.flat()) {
      const p = m.desk.men.get(l.id);
      if (!p) continue;
      const day = GAME_MARKS.find(([k, mark]) => m.crossed(l.id, k, mark));
      if (day)
        add(`day:${l.id}:${day[0]}:${day[1]}`, 80, () => [
          P(t.say("day", [`And that puts ${p.name} over ${day[1]} ${day[2]}.`, `That's ${day[1]} ${day[2]} today for ${p.name}. And counting.`]), 0.4),
          C(t.say("day-more", [`They've had no answer for ${p.last}. None. And I don't think there's one coming.`, (rec?.yards ?? 0) < 15 && `The scary thing is, it's been quiet. You look up, and there it is.`, `${p.last} has been the best player on the field, for long stretches of this.`, `And he's going to want the ball again.`]), 0.45),
        ]);
      if (!m.desk.playoffs && p.season) {
        const mark = SEASON_MARKS.find(([k, at]) => (p.season?.[k] ?? 0) + m.statWas(l.id, k) < at && m.season(l.id, k) >= at);
        if (mark) add(`season:${l.id}:${mark[0]}:${mark[1]}`, 96, () => [P(t.say("milestone", [`And with that, ${p.name} has ${mark[1]} ${mark[2]} on the season!`, `There it is! ${mark[1]} ${mark[2]} this year for ${p.name}!`]), 0.65), C(t.say("milestone-c", [`Good for him. You say it doesn't matter, and then you get there, and it matters.`, `In ${m.desk.week} weeks! Somebody get him that football.`]), 0.5)]);
      }
    }
  }

  // ---- The man of the moment ----
  const star = r ? (m.man(r.carrier) ?? m.man(r.target)) : null;
  if (star && r && !r.kick) {
    const good = m.teamOf(r.carrier ?? r.target) === o ? r.yards >= 8 || r.outcome === "Touchdown" : true;
    if (good) for (const idea of profile(m, star)) ideas.push(idea);
    // Only what `dayOf` will say: a back's catches or his carries.
    const catching = m.stat(star.id, "receiving_yards") >= m.stat(star.id, "rush_yards") && m.stat(star.id, "receptions") > 0;
    const touches = m.stat(star.id, catching ? "receptions" : "rushes");
    if (good && touches >= (catching ? 5 : 10) && star.group !== "QB") add(`sofar:${star.id}`, 54 + Math.min(14, touches), () => [C(t.say("so-far", [`They're just going to keep feeding ${star.last}. ${upper(dayOf(m, star))}, and nobody's stopped him yet.`, `I don't know how you don't know it's coming. It's ${star.last}! It's been ${star.last} all day!`, `${upper(dayOf(m, star))} for ${star.last}. Everybody else out there is just helping.`]), 0.45)], 45);
    const sins: [NoteKind, string][] = [["drop", "dropped one earlier"], ["fumble", "put one on the ground earlier"]];
    for (const [kind, what] of sins)
      if (good && !isTry(rec!) && (r.yards >= 15 || r.outcome === "Touchdown") && m.book.recall(star.id, kind, rec?.index).length)
        add(`redeem:${star.id}`, 88, () => [C(t.say("redeem", [`And remember, ${star.last} ${what}! You know what I like? They went right back to him.`, `Short memory! You have to have one. ${star.last} ${what}, and look at him now.`]), 0.55), ...(t.chance(0.4) ? [P(t.say("redeem-al", [`All is forgiven.`, `Funny how that works.`]))] : [])]);
  }
  const tackler = m.tackler;
  if (r && tackler && m.teamOf(m.last("Tackle")?.tackler) === d && r.yards <= 3) {
    const n = m.stat(tackler.id, "tackles");
    if (n >= 7) add(`tackles:${tackler.id}`, 50 + n, () => [C(t.say("tackles", [`I'm running out of ways to say ${tackler.last}'s name. That's ${n} tackles.`, `Where's the ball? Find ${tackler.last}. It's the same answer every time.`]))]);
    for (const idea of profile(m, tackler)) ideas.push({ ...idea, score: idea.score - 8 });
  }

  // ---- The quarterback ----
  const qb = m.man(5);
  const Q = qb?.last ?? "the quarterback";
  if (qb && !m.kick && qb.group === "QB") {
    const run = m.book.rhythm(o);
    if (run >= 7) add(`hot:${qb.id}`, 54 + 2 * run, () => [C(t.say("hot", [`Don't talk to ${Q} right now. Don't touch him. ${upper(count(run))} completions in a row.`, `That's ${count(run)} straight for ${Q}. There are about three times in your life the game slows down like that.`, `*${upper(count(run))} straight for ${Q}. Somebody turned his temperature down to zero.`]), 0.45)], 40), tone(qb.id, true);
    if (run <= -4) add(`cold:${qb.id}`, 60, () => [C(t.say("cold", [`Get him something easy! A screen, a slant, throw it to a lineman. He just needs to see one go in.`, `${Q} is pressing, Al. You can see it in his shoulders. ${upper(count(-run))} misses in a row, and every one of them's a little harder than the last.`]))], 40), tone(qb.id, false);
    const att = m.stat(qb.id, "pass_attempts");
    if (att >= 14) {
      const ypa = m.stat(qb.id, "pass_yards") / att;
      const ints = m.stat(qb.id, "interceptions_thrown");
      const tds = m.stat(qb.id, "pass_tds");
      if (ypa >= 8.5 && ints === 0 && !m.stat(qb.id, "fumbles")) add(`line:${qb.id}`, 54, () => [C(t.say("qb-good", [`I've been trying to find something ${Q} has done wrong, and I can't do it. ${upper(dayOf(m, qb))}.`, `This is as clean a game as you'll see. Nothing forced, nothing late. ${Q} just takes what's there, and there's a lot there.`]))]), tone(qb.id, true);
      else if (ints >= 2 && (ypa >= 7.5 || tds >= 2)) add(`line:${qb.id}`, 58, () => [C(t.say("qb-mixed", [`That's the ${Q} experience, isn't it? He'll win it for you, he'll lose it for you, sometimes on the same drive.`, `Half of what ${Q} has done today is brilliant, and the other half I'd like to burn the tape.`])), ...(t.chance(0.4) ? [P(`Which half did we just see?`)] : [])]);
      else if (ypa < 5 && (r?.yards ?? 0) < 8) add(`line:${qb.id}`, 56, () => [C(t.say("qb-bad", [`There's just nothing down the field for ${Q}. It's all dinks and dumps, and ${def.city} is happy to let you have it.`, `I don't know if ${Q} doesn't see it or doesn't trust it, but that ball's not going anywhere.`]))]), tone(qb.id, false);
    }
  }

  // ---- Play calling ----
  if (!m.kick && rec) {
    const last = m.book.recent(o, 8);
    const inRow = (kind: string) => {
      const k = last.findIndex((x) => x.kind !== kind);
      return k < 0 ? last.length : k;
    };
    if (inRow("Run") >= 5 && rec.yards >= 3) add(`runs:${o}`, 62, () => [C(t.say("pound", [`They're not even pretending anymore. Run, run, run, run, run. Stop it if you can.`, `This is the offensive line's favorite kind of drive. Nobody has to back up. You just go hit somebody.`, `And you know what this sets up? One play action, and there won't be a safety within twenty yards of it.`]), 0.45)], 30);
    if (inRow("Pass") >= 7 && !m.twoMinute && m.lead >= -8) add(`passes:${o}`, 54, () => [C(t.say("air", [`Did they lose the running plays? Somebody check under the bench.`, `They've thrown it ${count(inRow("Pass"))} straight times. You do that, and the guys rushing the passer stop even looking for the run.`]))], 40);
    if (mine.rushes >= 14) {
      const ypc = mine.rush_yards / mine.rushes;
      if (ypc >= 5.4 && rec.kind === "Run" && rec.yards >= 4) add(`ground:${o}`, 60, () => [C(t.say("ground", [`If you're getting ${ypc.toFixed(1)} every time you hand it off, why would you ever throw it? I'm asking. Why?`, `${def.city} is going to have to put another man in the box, and ${off.city} is just waiting for them to do it.`]))]);
      if (ypc <= 2.5 && rec.kind === "Run" && rec.yards <= 2) add(`noground:${o}`, 58, () => [C(t.say("no-ground", [`I admire the commitment, I do. But there is nothing there for ${off.city} on the ground, and there hasn't been all day.`, `You know the definition of insanity, Al? That's their running game.`]))]);
    }
    if (mine.third_downs >= 7 && rec.downs?.down === 3) {
      const pct = mine.third_conversions / mine.third_downs;
      const line = `${mine.third_conversions} for ${mine.third_downs}`;
      if (pct <= 0.2) add(`third:${o}`, 66, () => [P(t.say("third-q", [`What's going wrong for ${off.city}, Claude?`, `So what do you do, if you're ${off.city}?`])), C(t.say("third-bad", [`It's what happens on 3rd down. They're ${line}. You can't keep walking back to that bench and expect your defense to love you.`, `Win one 3rd down. Just one! They're ${line}, and everything else comes from that.`]))]);
      if (pct >= 0.6) add(`third:${o}`, 62, () => [C(t.say("third-good", [`You know what that does to a defense? You play two good downs, you think you're done, and you're not done. ${upper(line)} on 3rd down.`, `That's the most demoralizing thing in football. 3rd down, you've got them, and then you don't. ${upper(line)}!`]))]);
    }
    if (mine.red_zone_trips >= 3 && mine.red_zone_tds <= mine.red_zone_trips / 3 && r?.outcome !== "Touchdown") add(`red:${o}`, 60, () => [C(t.say("red", [`They've been inside the 20 ${times(mine.red_zone_trips)}, and they've got ${some(mine.red_zone_tds, "touchdown")}. You can't keep knocking and never go in.`, `Everything's easy until they get close. The field gets short, the windows get small, and they just lock up.`]))]);
  }

  // ---- Somebody being picked on, or nobody daring to ----
  for (const l of box.players[d]) {
    const p = m.desk.men.get(l.id);
    if (!p || !["CB", "S", "LB"].includes(p.group) || m.man(r?.cover)?.id !== p.id) continue;
    const [seen, caught, gave] = [l.cover_targets ?? 0, l.cover_catches ?? 0, round(l.cover_yards ?? 0)];
    if (seen >= 5 && caught / seen >= 0.7 && gave >= 60 && (rec?.yards ?? 0) >= 5) add(`target:${p.id}`, 74, () => [C(t.say("picked-on", [`This is getting uncomfortable. They have found ${p.last}, and they are not going to leave him alone. ${caught} catches, ${gave} yards.`, `Somebody help ${p.last}! Roll a safety over there, tell a joke, pull the fire alarm, something. That's ${gave} yards on him.`]), 0.45)]);
    if (seen >= 5 && caught / seen <= 0.35) add(`lock:${p.id}`, 68, () => [C(t.say("lockdown", [`I'd just stop throwing at ${p.last}. They've tried ${times(seen)}, and they've got ${count(caught)} to show for it.`, `That side of the field's closed. ${p.last} has the keys, and he's gone home.`]))]);
  }

  // ---- Where's he been? ----
  if (second && !m.kick && off.starters.size) {
    const quiet = off.stars.find((p) => !m.hurt(p.id) && p.group === "WR" && p.pct >= 80);
    if (quiet && box.players[o].some((l) => l.id === quiet.id && (l.snaps_offense ?? 0) > 10) && m.stat(quiet.id, "targets") <= 2 && mine.pass_attempts >= 15)
      add(`quiet:${quiet.id}`, 66, () => [P(t.say("quiet-q", [`You know who we haven't talked about? ${quiet.name}.`, `Has anybody seen ${quiet.name}?`])), C(t.say("quiet", [`No! And that's their best weapon! ${upper(some(m.stat(quiet.id, "targets"), "target"))}! Draw one up in the dirt if you have to.`, `He's out there, Al. He's running his routes. He's just doing it for the exercise.`]), 0.45)]);
  }

  // ---- Drives ----
  const all = drives(log);
  const drive = all.at(-1);
  if (drive && rec && !isTry(rec) && !m.kick) {
    const over = drive.end !== null;
    if (over && drive.end === "touchdown" && drive.plays >= 10) add(`drive:${all.length}`, 74, () => [P(`${upper(count(drive.plays))} plays on that drive.`), C(t.say("long-drive", [`And that's worse than a bomb, if you're the defense. A bomb, you shake your head and go sit down. That, you had to live through.`, `That's the kind of drive that wins you the fourth quarter. Those guys on defense are going to feel that one later.`, m.o === 1 && !m.desk.title && `That's how you take the air out of a building. Nothing fancy. Just, here we come, and you can't stop it.`]))], 60);
    if (over && drive.end === "touchdown" && drive.plays <= 3 && drive.yards >= 50) add(`quick:${all.length}`, 74, () => [C(t.say("quick-strike", [`Blink and you missed it! I was still writing down the last one.`, `That's the thing about ${off.city}. You do everything right for a whole quarter, and then it takes them ${some(drive.plays, "snap")}.`, `*Talk about low latency.`]), 0.55)]);
    const straight = [...all].reverse().filter((x) => x.team === o && x.end);
    const stop = straight.findIndex((x) => x.end !== "touchdown" && x.end !== "field goal");
    const inARow = stop < 0 ? straight.length : stop;
    if (over && inARow >= 4) add(`scoring:${o}`, 70, () => [C(t.say("in-a-row", [`${upper(count(inARow))} drives in a row, and they've scored on every one of them. ${def.city} doesn't need an adjustment, they need a miracle.`, `They've scored on ${count(inARow)} straight. At this point you just try to keep up.`]), 0.45)]);
  }

  if (m.kick === "Punt" && drive?.end === "punt" && drive.plays <= 3) {
    const quick = all.filter((x) => x.team === o && x.end === "punt" && x.plays <= 3).length;
    if (quick >= 3) add(`three:${o}`, 78, () => [C(t.say("three-again", [`That's ${count(quick)} three-and-outs for ${off.city}. That punter is going to need ice.`, `${off.city} comes out, ${off.city} goes in, and that's ${times(quick)} now. Their own defense is looking at them like, really?`, `${upper(count(quick))} times now, ${off.city} has run three plays and punted. That's not a slump, that's a schedule.`]))]);
  }

  // ---- The score ----
  const margin = Math.abs(score[0] - score[1]);
  const up = score[0] >= score[1] ? 0 : 1;
  const ahead = m.side(up).city;
  const behind = m.side(1 - up).city;
  if (rec && !isTry(rec) && (score[0] !== rec.before[0] || score[1] !== rec.before[1])) {
    const run = unanswered(log);
    if (run && run[1] >= 14) add(`run:${run[0]}:${Math.floor(run[1] / 14)}`, 76, () => [P(t.say("unanswered", [`That's ${run[1]} in a row for ${m.side(run[0]).city}.`, `${m.side(run[0]).city} has the last ${run[1]} points of this game.`]), 0.4), C(t.say("momentum", [m.desk.title ? `And you can feel it, can't you?` : run[0] === 0 ? `And you can feel it, can't you? Listen to this place!` : `And you can feel it, can't you? It just got very quiet in here.`, `The analytics people will tell you momentum isn't real. I am the analytics people, and I'm telling you it's real.`, `*That's what we call a strong trend line.`]), 0.5)]);
    const s = swings(log);
    if (s.flipped === rec.index && s.changes >= 3) add(`swings:${s.changes}`, 72, () => [P(t.say("changes", [`The ${ordinal(s.changes)} lead change of this game.`, `And back and forth we go.`]), 0.4), C(t.say("swings", [`Whoever has it last. That's all this is going to be. Whoever has it last.`, `I don't want this one to end. Can we get overtime? I'm putting in for overtime.`]), 0.5)]);
    for (const team of [0, 1] as const) {
      const was = s.most[team === 0 ? 1 : 0];
      const now = score[team] - score[1 - team];
      if (was >= 10 && now >= -3 && score[team] > rec.before[team]) add(`back:${team}`, 84, () => [C(t.say("comeback", [`They were down ${was}! ${was}! People were on their way to the car!`, `Nobody on that ${m.side(team).city} sideline ever put his head down. Down ${was}, and here they come.`]), 0.65)]);
    }
  }
  if (second && m.desk.underway && !m.desk.title && m.o === 0 && off.stars.length && score[m.o] < score[m.d] && margin >= 10 && m.period === 4) add("crowd-gone", 48, () => [P(t.say("crowd-gone", [`Some empty seats starting to show up here in ${m.side(0).city}.`, `A few folks here have decided to beat the traffic.`])), C(t.say("crowd-gone-c", [`I've never understood that. What are you going to do, sit in the driveway?`, `They're going to hear a roar in the parking garage and hate themselves.`]))]);
  if (second && margin >= 21) {
    add("blowout", 50, () => [C(t.say("blowout", [`I'm looking for something nice to say about ${behind}, and I'm going to need another minute.`, `If I'm ${ahead}, I start getting some people out of here. You don't want to lose somebody in a game like this.`, `*I ran ten thousand simulations of the rest of this one. I don't want to spoil it for anybody.`])), ...(t.chance(0.6) ? [P(t.say("blowout-al", [`Take your time. We've got the whole ${m.period === 3 ? "second half" : "fourth quarter"}.`, `There are a few people out there who still find this score very interesting.`]))] : [])]);
    const ovr = m.side(1 - up).ovr - m.side(up).ovr;
    if (ovr >= 3) add("upset", 78, () => [C(t.say("upset", [`Nobody had this. Nobody! On paper ${behind} is the better team, and they're getting run out of the building.`, `This is why you don't hand out trophies in the preseason. ${behind} has the better roster, and it hasn't mattered one bit.`]))]);
  }
  if (m.desk.title && m.period === 4 && m.clock <= 150 && margin > 0)
    add("title-end", 92, () => [C(margin <= 8 ? t.say("title-tight", [`Somebody over there is going to remember this for the rest of his life, Al. So is somebody on the other side.`, `You dream about this when you're eight years old. Nobody ever dreams about losing it.`]) : t.say("title-won", [`Look at that ${ahead} sideline. They know. Grown men, and they can't stand still.`, `They're hugging over there on the ${ahead} side. I won't tell them there's time left if you don't.`]), 0.55)]);
  if (m.period >= 4 && margin <= 8 && m.clock < 480) add("close", 58, () => [C(t.say("tight-game", [`My hands are sweating, Al, and I don't have hands.`, `Nobody's sitting down anymore. I'm not sitting down.`, `This is the part you can't coach. Somebody has to want the ball.`, `This is it. Everything you did all week, all of it, it comes down to who makes one play here.`, `Somebody's about to be a hero, and somebody's not going to sleep.`]), 0.55)]);
  // Of interest to some.
  const { total, favorite } = m.desk.odds;
  if (rec && m.left < 1500 && m.period <= 4) {
    const points = (s: [number, number]) => s[0] + s[1];
    if (points(rec.before) < total && points(score) > total) add("over", 82, () => [P(t.say("over", [`And that'll take the total past ${half(total)}, which is of no interest to anybody, I'm sure.`, `That's ${points(score)} points now. There was a cheer just then from some living rooms far from here.`]), 0.35), C(t.say("over-c", [`I don't know what you mean, Al.`, `You have that number memorized, don't you.`]), 0.45)]);
    const [then, now] = [covers(m.desk.odds, rec.before), covers(m.desk.odds, score)];
    if (favorite >= 0 && m.left < 240 && score[0] !== score[1] && then !== null && then !== now) add("cover", 88, () => [P(t.say("cover", [`That may or may not decide the game. I assure you it has decided something for somebody.`, `And there are people who care about that score for entirely different reasons.`]), 0.35), C(t.say("cover-c", [`${upper(half(m.desk.odds.spread))}, was it?`, `You're smiling, Al.`]), 0.45)]);
  }
  // The machine, and the man who doesn't care for it.
  const p = chance(m, score);
  const sure = percent(Math.max(p, 1 - p));
  const fav = p >= 0.5 ? 0 : 1;
  if (m.period >= 2 && sure >= 55 && sure <= 93) add("model", second ? 52 : 44, () => [C(t.say("model", [`The analytics have ${m.side(fav).city} at ${sure} percent to win this right now.`, `${LAB} gives ${m.side(fav).city} ${an(sure)} percent chance from here.`, `I just ran the numbers, Al, and it's ${m.side(fav).city}, ${sure} percent to win.`])), P(t.say("model-al", [`And what did it have before the game?`, `Did it see that last play coming?`, `I'll stick with watching, thanks.`, `Does it do lottery numbers?`, `I've seen ${sure} percent lose, Claude.`, `I'd like to see it call a screen pass.`, m.period === 4 && `And there's still time for it to be wrong.`])), C(t.say("model-c", [`We're still gathering feedback on that.`, `It's directionally correct.`, `It's having a better night than you are.`, `It's very confident. That's not the same thing as right.`]), 0.45)], 60);

  // And when it comes down to one drive.
  const d1 = m.downs;
  if (m.period === 4 && m.clock <= 300 && margin <= 8 && d1 && rec && rec.score.join() === rec.before.join() && !rec.turnover && !m.kick && (d1.down < 3 || rec.converted)) {
    // Where the ball is now counts for a lot with this little left.
    const ball = (o === 0 ? 1 : -1) * worth(m.endYard(o), rec.converted ? 1 : d1.down + 1);
    const home = chance(m, score, m.left, ball);
    const mineNow = percent(o === 0 ? home : 1 - home);
    const short = score[d] - score[o];
    add("model-late", 90, () => [C(t.say("model-late", [`${LAB} has ${off.city} at ${mineNow} percent to win from here. ${short > 0 ? "I've seen people do more with less." : "That's a lot of trust in a defense."}`, `For what it's worth, the analytics say ${mineNow} percent for ${off.city} right now. ${short > 0 ? `${upper(count(short))} down, and the ball in their hands.` : `Get a first down or two, and that number goes up in a hurry.`}`]), 0.5)], 22);
  }

  // ---- Who they are this season ----
  for (const team of [0, 1] as const) for (const idea of form(m, team)) ideas.push(idea);
  return ideas;
}

/** A team's season, and how today fits it. */
export function form(m: Moment, team: 0 | 1): Idea[] {
  const t = m.talk;
  const ideas: Idea[] = [];
  const s = m.side(team);
  const add = (key: string, score: number, make: () => Turn[]) => ideas.push({ key: `${key}:${team}`, score, make });
  const games = s.wins + s.losses + s.ties;
  const size = m.desk.teams.length;
  const mine = m.o === team;
  const good = (m.result?.yards ?? 0) >= 8;
  if (games >= 3 && !m.kick && m.result && !m.rec?.turnover && !m.has("Fumble")) {
    const pass = m.result.kind === "Pass";
    const units: [keyof Side["units"], boolean, boolean, string, string][] = [["PassOffense", true, true, "throws it", "throwing it"], ["RushOffense", true, false, "runs it", "running it"], ["PassDefense", false, true, "defends the pass", "defending the pass"], ["RushDefense", false, false, "stops the run", "stopping the run"]];
    for (const [unit, attack, air, verb, doing] of units) {
      const rank = s.units[unit] ?? 0;
      if (!rank || attack !== mine || air !== pass) continue;
      const gained = m.result.yards;
      if (gained > 2 && gained < 8) continue;
      const won = attack === good;
      const best = rank <= Math.max(1, size * 0.1);
      const worst = rank > size - Math.max(1, size * 0.1);
      if (best && won) add(`best-${unit}`, 56, () => [C(t.say("best-unit", [`${rank === 1 ? "Nobody" : "Hardly anybody"} in this league ${verb} better than ${s.city}, and you see why. They do it when you know it's coming.`, `This is who they are, Al. Ask anybody around the league about ${s.city}, and the first thing they'll tell you is how well it ${verb}.`]))]);
      if (worst && !won) add(`worst-${unit}`, 56, () => [C(t.say("worst-unit", [`This has been the story of the season for ${s.city}. ${rank === size ? "Nobody in the league" : "Hardly anybody"} ${verb} worse, and it's not getting fixed tonight.`, `You can hide a lot of things in this league. ${s.city} is ${ordinal(rank)} out of ${size} at ${doing}, and everybody has seen the tape.`]))]);
      if (best && !won) add(`best-beat-${unit}`, 60, () => [C(t.say("best-beat", [`That doesn't happen to ${s.city} very often. ${rank === 1 ? "Nobody" : "Hardly anybody"} ${verb} better, and they look ordinary right there.`]))]);
    }
  }
  if (games >= 3 && team === 0 && !m.desk.title) {
    const home = s.results.filter((g) => g.home);
    const won = home.filter((g) => g.us > g.them).length;
    if (home.length >= 3 && (won === home.length || won === 0)) add("home", 52, () => [C(won ? t.say("home-good", [`They haven't lost in this building all year, and you come in here and you understand it. It's right on top of you.`, `${won} and 0 in this place. Nobody wants to come here.`]) : t.say("home-bad", [`They still haven't won one in front of these people. 0 for ${home.length}. And God bless them, they keep showing up.`]))]);
  }
  if (!m.desk.playoffs && m.desk.week > m.desk.weeks * 0.6 && games)
    add("picture", 54, () => [C(s.seed ? t.say("in", [`${s.city} would be in the playoffs if it ended today. But it's a little early to be printing the shirts.`, `There's a difference between being in the playoff picture and being in the playoffs. ${s.city} needs to win this one.`]) : t.say("out", [`${s.city} is on the outside looking in right now, and they know it. You lose this one, you start needing other people to help you.`, `This is about as close as it gets to a must-win for ${s.city}.`]))]);
  const wild = s.tendencies;
  if (mine && wild.pass > 0.72) add("pass-happy", 42, () => [C(t.say("pass-happy", [`They'd throw it at the coin toss if you let them, this ${s.city} bunch.`]))]);
  if (!mine && wild.blitz > 0.7) add("blitzers", 46, () => [C(t.say("blitzers", [`This ${s.city} defense can't help itself. They see a quarterback, they've got to go get him. You know it's coming, you just don't know who.`]))]);
  if (mine && s.aggression > 0.75) add("gambler", 44, () => [C(t.say("gambler", [`Keep an eye on ${s.city} on 4th down today. This staff would go for it in a board game.`]))]);
  return ideas;
}

/** Something said before the snap: a matchup, a guess, the crowd. Short, since the snap won't wait. */
export function tips(m: Moment): (Idea & { tip?: Tip })[] {
  const t = m.talk;
  const d = m.downs;
  if (m.kick || !d) return [];
  const ideas: (Idea & { tip?: Tip })[] = [];
  const big = d.down >= 3 || (d.goal && d.distance <= 6);
  let best: { to: Man; on: Man; gap: number } | null = null;
  for (const [def, rec] of m.info.diagram.man) {
    const [on, to] = [m.man(def), m.man(rec)];
    if (!on || !to || !["WR", "TE", "RB"].includes(groupOf(to.position))) continue;
    const gap = to.ovr - on.ovr;
    if (gap >= MISMATCH && (!best || gap > best.gap)) best = { to, on, gap };
  }
  if (best) {
    const { to, on } = best;
    ideas.push({
      key: `watch:${to.id}`,
      score: 46 + best.gap / 2 + (big ? 14 : 0),
      tip: { kind: "match", receiver: to.id, defender: on.id },
      make: () => [C(t.say("watch", [`Watch ${m.nm(to)} here.`, `Ooh, ${m.nm(to)} on ${m.nm(on)}. I like that.`, `${m.nm(on)} is all alone on ${m.nm(to)}!`, `I'd go to ${m.nm(to)}.`]), 0.45)],
    });
  }
  const nursing = m.period >= 4 && m.lead > 0;
  const kind = d.distance <= 2 ? "run" : d.distance >= 7 && !nursing ? "pass" : null;
  if (kind && d.down >= 2 && (d.down === 3 || t.chance(0.25)))
    ideas.push({ key: "guess", again: 26, score: 42, tip: { kind }, make: () => [C(kind === "run" ? t.say("guess-run", [`They're running it.`, `This is a run, Al.`]) : t.say("guess-pass", [`Here comes a throw.`, `I think he's throwing it.`]))] });
  if (m.o === 1 && big && !m.desk.title) ideas.push({ key: "noise", again: 34, score: 48 + (m.late ? 14 : 0), make: () => [C(t.say("noise", [`Listen to this place!`, `It is loud in here!`, `He can't hear a thing down there.`]), 0.6)] });
  if (d.down === 4 && !(m.period >= 4 && m.lead < 0 && m.left < 240)) ideas.push({ key: "fourth", again: 14, score: 58, make: () => [C(t.say("decision", [`Oh, I like this.`, `Boy, this is gutsy.`, `Here we go!`]), 0.6)] });
  return ideas;
}

/** What he'd do with a decision that's been put to the coach. */
export function advice(t: PhraseBook, d: Decision): Turn[] {
  if (d.type === "Try" && d.recommended === "TwoPoint") return [C(t.say("go-two", [`I'd go for two here, Al. The math likes it, and so do I.`, `This is a spot to think about two.`]), 0.4)];
  if (d.type !== "FourthDown") return [];
  const { go, punt, field_goal: kick } = d.values;
  const other = Math.max(d.recommended === "Go" ? -9 : go, d.recommended === "Punt" ? -9 : punt, d.recommended === "FieldGoal" || kick === null ? -9 : kick);
  const mine = d.recommended === "Go" ? go : d.recommended === "Punt" ? punt : (kick ?? 0);
  const close = mine - other < 0.25;
  if (d.recommended === "Go") return [C(close ? t.say("ask-go-close", [`It's close, but I'd keep the offense out there.`, `Coin flip. Me? I'm going for it.`]) : t.say("ask-go", [`Leave them out there! You have to go for this.`, `I don't think this is hard. Go for it.`]), 0.5)];
  if (d.recommended === "FieldGoal") return [C(close ? t.say("ask-fg-close", [`I'd take the points, but I wouldn't argue with you if you went.`, `It's close. I'd send the kicker out.`]) : t.say("ask-fg", [`Take the points, coach. That's about ${round(d.fg_chance * 100)} percent from here.`, `Send the kicker out. ${round(d.fg_chance * 100)} percent of the time, that's three points.`]), 0.35)];
  return [C(close ? t.say("ask-punt-close", [`You could go. I'd punt it, but you could go.`, `Tough one. I'd kick it away and trust the defense.`]) : t.say("ask-punt", [`Punt it. Live to fight another day.`, `This one's easy. Kick it away.`]), 0.3)];
}
