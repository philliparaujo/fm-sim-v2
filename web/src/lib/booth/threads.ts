// The stories of a game. Before the kickoff the booth picks a few things
// to follow (a matchup, a grudge, a record in reach, and always
// a prediction of Collinsworth's), says why, comes back to each when the
// game gives it a reason to, and settles them at the end. What he's got
// right and wrong is kept from game to game (`Memory`), and Michaels
// keeps the count.

import type { Rec } from "./book.ts";
import { SEASON_MARKS, talk, type Turn } from "./color.ts";
import { standIn, type Desk, type Man, type Side } from "./desk.ts";
import type { Moment } from "./moment.ts";
import { covers, half } from "./odds.ts";
import { type PhraseBook, an, count, ordinal, round, some, times, upper, yards } from "./words.ts";

const C = (text: string, energy = 0.35): Turn => ({ who: 1, text, energy });
const P = (text: string, energy = 0.25): Turn => ({ who: 0, text, energy });

/** His predictions so far, over every game watched. */
export type Memory = { right: number; wrong: number };

export type Thread = {
  key: string;
  /** Who it's about: there's no more of it if he's hurt. */
  who?: number[];
  /** How good a story it is, to pick which to tell. */
  worth: number;
  /** Said before the kickoff, or early on. */
  tease: () => Turn[];
  /** Whether now, in the middle of the game, is the time to bring it up: `m` is the play coming up. */
  ok?: (m: Moment) => boolean;
  /** Michaels tells all of it: it isn't told again if Collinsworth never gets to answer. */
  told?: boolean;
  /** The same in a breath, for key moments. */
  brief?: () => Turn[];
  /** After a play that's part of it: what there is to add, and how much it's worth. */
  watch?: (m: Moment) => { score: number; /** Plays until it can come up again. */ again?: number; make: () => Turn[] } | null;
  /** At the half, and at the end: how it came out. `won` is the winner's side, -1 in a tie. */
  half?: (m: Moment) => Turn[] | null;
  close?: (m: Moment, won: number) => Turn[] | null;
};

const starters = (s: Side, desk: Desk, pos: string): Man[] =>
  (s.depth.order[pos] ?? [])
    .map((id) => desk.men.get(id))
    .filter((m): m is Man => !!m && m.out === 0)
    .slice(0, s.depth.starters[pos] ?? 1);

/** Everything there is to follow in this game, best first. */
export function castThreads(desk: Desk, t: PhraseBook, memory: Memory): Thread[] {
  const all: Thread[] = [];
  const [home, away] = desk.sides;
  for (const s of desk.sides) {
    const other = s === home ? away : home;
    duel(all, desk, t, s, other);
    trenches(all, desk, t, s, other);
    missing(all, desk, t, s);
    reach(all, desk, t, s);
    picky(all, t, s, other);
    aim(all, desk, t, s, other);
    legs(all, desk, t, s);
    front(all, desk, t, s, other);
  }
  grudge(all, desk, t);
  strength(all, desk, t);
  form(all, desk, t);
  margins(all, desk, t);
  // What they talked about in the last game or two can rest.
  for (const x of all) x.worth -= [26, 14][t.since(x.key.split(":")[0])] ?? 0;
  all.sort((a, z) => z.worth - a.worth);
  // One story of a kind and one about a man, and always his prediction.
  const used = new Set<string>();
  const picked = all.filter((x) => {
    const parts = x.key.split(":");
    return !parts.some((p) => used.has(p)) && parts.forEach((p) => used.add(p)) === undefined;
  });
  return [...picked.slice(0, 4), prediction(desk, t, memory)];
}

/** A great receiver and the man who has to cover him. */
function duel(all: Thread[], desk: Desk, t: PhraseBook, s: Side, other: Side) {
  const star = starters(s, desk, "WR").sort((a, z) => z.ovr - a.ovr)[0];
  const corners = starters(other, desk, "CB");
  const weak = [...corners].sort((a, z) => a.ovr - z.ovr)[0];
  const strong = [...corners].sort((a, z) => z.ovr - a.ovr)[0];
  if (!star || !weak) return;
  const gap = star.ovr - weak.ovr;
  if (gap >= 11) {
    all.push({
      key: `duel:${star.id}`,
      who: [star.id, weak.id],
      worth: 50 + gap + (star.pct - 70) / 3,
      tease: () => [
        C(t.say("duel", [`I want everybody to remember a name tonight. ${weak.name}. He's a corner for ${other.city}, and ${star.name} is going to be lined up across from him.`, `If I'm ${s.city}, I've had one thing circled since Monday. ${star.last} on ${weak.last}. I'm throwing it at him until somebody makes me stop.`, `Here's the one I drove the producers crazy about all week. ${star.name}, for ${s.city}, and the man on him is ${weak.name}. That's not a fair fight.`, `You can have the quarterbacks. Give me ${star.name} against ${weak.name}, all night long.`, `I graded every matchup in this game, and one of them lit up. ${star.name}, ${star.ovr} overall. ${weak.name}, across from him, ${weak.ovr}. They're going to find that.`, `If you only watch one thing tonight, watch the outside. When ${star.name} lines up over ${weak.name}, the ball's going there.`, `Somebody has to cover ${star.name}, and tonight that's ${weak.name}. I'd have a safety over there before they finish the coin toss.`])),
        ...talk(t.pair("duel-pair", [[`And if you're ${weak.last}?`, `I'd want help. Early.`], [`Does ${weak.last} know about this?`, `Oh, he knows. He's known all week.`], [`So what does ${weak.last} do about it?`, `You pray for a pass rush.`], [`You've put a lot of thought into this.`, `I've put a lot of film into this.`], [`Can he hold up for four quarters?`, `He can hold up for one. Then we'll see.`], [`And what would you tell ${weak.last}?`, `Keep him in front of you, and don't read the papers.`]])),
      ],
      watch: (m) => {
        const r = m.result;
        if (!r || r.kind !== "Pass" || m.man(r.target)?.id !== star.id) return null;
        const at = m.man(r.cover)?.id === weak.id;
        const [n, yds] = [m.stat(star.id, "receptions"), round(m.stat(star.id, "receiving_yards"))];
        if (r.yards >= 12 && at) return { score: 86, make: () => [C(t.say("duel-hit", [`There's the matchup! ${weak.last} on an island, and ${star.last} just took the boat.`, `That's what we talked about earlier! It's ${star.last}, it's ${weak.last}, and it's not fair.`, `And here we go. Once you find it, you keep going back. ${upper(some(n, "catch", "catches"))} now, ${yards(yds)}.`]), 0.6)] };
        if (r.outcome === "Incomplete" && at && (m.has("Breakup") || m.has("PunchOut"))) return { score: 78, make: () => [C(t.say("duel-miss", [`How about ${weak.last}! Everybody's had him buried since the coin toss, me included, and he goes and makes that play.`, `Good for ${weak.last}. I've been up here telling people he can't cover ${star.last}, and he just covered ${star.last}.`]), 0.55), P(t.say("duel-miss-al", [`Would you like to revise your remarks?`, `He may have heard you.`]))] };
        return null;
      },
      half: (m) => {
        const [n, yds] = [m.statWas(star.id, "receptions"), round(m.statWas(star.id, "receiving_yards"))];
        return yds >= 60 ? [C(`And it's the matchup we talked about. ${star.last} has ${n} catches for ${yds} yards already.`)] : m.statWas(star.id, "targets") <= 2 ? [C(`I still don't understand why ${star.last} isn't getting the football. They've got the matchup they want, and they're ignoring it.`)] : null;
      },
      close: (m, won) => {
        const yds = round(m.statWas(star.id, "receiving_yards"));
        const on = m.was(weak.id)?.cover_yards ?? 0;
        if (yds >= 90) return [C(`We told you about ${star.last}${on >= 0.5 * yds ? ` and ${weak.last}` : ""}, and he finished with ${yds} yards.${desk.sides[won]?.id === s.id ? " That's your ballgame." : " It just wasn't enough."}`)];
        return yds < 45 ? [C(`And I'll eat this one. I thought ${star.last} would have a big night against ${weak.last}. He had ${yds > 0 ? yards(yds) : "nothing"}. Tip your cap to ${weak.last} and that whole secondary.`)] : null;
      },
    });
  } else if (strong && star.pct >= 85 && strong.pct >= 85) {
    all.push({
      key: `duel:${star.id}`,
      who: [star.id, strong.id],
      worth: 74,
      tease: () => [C(t.say("best-on-best", [`This is the one I bought the ticket for. ${star.name} against ${strong.name}. Best on best. Somebody's going to win that, and I don't know who.`]))],
      watch: (m) => {
        const r = m.result;
        if (!r || m.man(r.target)?.id !== star.id || m.man(r.cover)?.id !== strong.id) return null;
        if (r.yards >= 12) return { score: 82, make: () => [C(t.say("best-hit", [`Round goes to ${star.last}! And believe me, ${strong.last} is keeping score, too.`, `That's the fight we came to see, and ${star.last} just landed one.`]), 0.55)] };
        if (r.outcome === "Incomplete") return { score: 70, make: () => [C(t.say("best-miss", [`${strong.last} wins that one. Those two are going to do this all night.`, `I love it. Nobody's helping ${strong.last}, and he doesn't want any.`]), 0.45)] };
        return null;
      },
    });
  }
}

/** A pass rusher, and the lineman across from him. */
function trenches(all: Thread[], desk: Desk, t: PhraseBook, s: Side, other: Side) {
  const star = starters(s, desk, "DL").sort((a, z) => z.ovr - a.ovr)[0];
  const weak = starters(other, desk, "OL").sort((a, z) => a.ovr - z.ovr)[0];
  if (!star || !weak || star.pct < 85 || star.ovr - weak.ovr < 10) return;
  const qb = starters(other, desk, "QB")[0]?.last ?? "that quarterback";
  all.push({
    key: `rush:${star.id}`,
    who: [star.id, starters(other, desk, "QB")[0]?.id ?? -1],
    worth: 46 + star.ovr - weak.ovr + (star.pct - 80) / 2,
    tease: () => [
      C(t.say("rush", [`For me it starts up front, and I know you're shocked. ${star.name} is going to spend the night trying to ruin ${qb}'s evening. I'm not sure ${other.city} has anybody who can stop him.`, `If you're ${qb}, you go to bed thinking about one guy. It's ${star.name}.`, `${star.name} against that ${other.city} line. If they try to block him with one man, I give it about a quarter before they change their minds.`, `Find ${star.name} before every snap tonight. ${qb} will be doing the same thing.`, `I've got ${star.name} at ${star.ovr} overall, and the man trying to block him, ${weak.last}, at ${weak.ovr}. ${qb} had better get rid of it in a hurry.`])),
      ...talk(t.pair("rush-pair", [[`You do love a pass rusher.`, `I do. I just wouldn't want to be standing in front of one.`], [`And they'll ask ${weak.last} to help with that?`, `They'd better ask everybody.`], [`And it's ${weak.last} across from him.`, `Him and a tight end and a prayer.`], [`How do you slow a man like that down?`, `You run right at him, and you hope he gets tired.`], [`You sound a little excited about this.`, `I've been up since five.`]])),
    ],
    watch: (m) => {
      const e = m.last("Sack");
      if (m.result?.outcome !== "Sack" || m.man(e?.by)?.id !== star.id) return null;
      const n = m.stat(star.id, "sacks");
      return { score: 90, make: () => [C(n >= 2 ? t.say("rush-more", [`${upper(count(n))}! We told you about ${star.last}. You go to bed thinking about him, you wake up thinking about him, and there he is.`, `That's ${count(n)} for ${star.last}, and nobody over there has an answer. I said bring a prayer. They should've brought two.`]) : t.say("rush-hit", [`There he is! It was just a matter of time with ${star.last}.`, `That's the guy! That's who we've been talking about since we came on the air.`]), 0.65)] };
    },
    close: (m) => {
      const n = m.statWas(star.id, "sacks");
      return n >= 2 ? [C(`${star.last} finished with ${some(n, "sack")}. ${qb} is going to be hearing footsteps in the shower.`)] : n === 0 && m.before.stats[desk.sides[0].id === other.id ? 0 : 1].sacks <= 1 ? [C(`I thought ${star.last} would take this game over, and he never got home. Give that ${other.city} line a raise. Give them all a raise.`)] : null;
    },
  });
}

/** A starter who's out, and the man who has his job tonight. */
function missing(all: Thread[], desk: Desk, t: PhraseBook, s: Side) {
  const gone = s.missing[0];
  if (!gone || gone.ovr < 68) return;
  const sub = standIn(s, desk.men, gone);
  if (!sub) return;
  const qb = gone.group === "QB";
  all.push({
    key: `sub:${sub.id}`,
    who: [sub.id],
    worth: 44 + (gone.ovr - sub.ovr) * 1.5 + (qb ? 30 : 0),
    tease: () => [P(t.say("sub", [`${s.city} is without ${gone.last} tonight.`, `No ${gone.last} for ${s.city}.`])), C(t.say("sub-c", [`And that's a big one. So it's ${sub.name}, and I promise you, the other sideline knows exactly where he is.`, `You lose a man who grades out at ${gone.ovr}, and you put in one who grades out at ${sub.ovr}. They'll tell you it's next man up. It's always next man up until the ball's snapped.`]))],
    watch: fillIn(t, gone, sub).watch,
  });
}

/** The man who's in for somebody hurt, watched from there on. */
export function fillIn(t: PhraseBook, gone: Man, sub: Man): Thread {
  return {
    key: `sub:${sub.id}`,
    who: [sub.id],
    worth: 0,
    tease: () => [],
    watch: (m) => {
      const r = m.result;
      if (!r) return null;
      const made = (m.man(r.carrier)?.id === sub.id && r.yards >= 15) || (m.man(m.last("Interception")?.player)?.id === sub.id) || (m.man(m.last("Sack")?.by)?.id === sub.id);
      if (made) return { score: 84, make: () => [C(t.say("sub-good", [`And that's ${sub.name}! He's only out there because ${gone.last} is hurt, and look at him go!`, `You want to talk about next man up? That's the next man!`]), 0.6)] };
      const beat = m.man(r.cover)?.id === sub.id && r.yards >= 15;
      const sacked = r.outcome === "Sack" && m.events.some((e) => e.type === "BeatBlock" && e.rusher === m.last("Sack")?.by && m.man(e.blocker)?.id === sub.id);
      if (beat || sacked) return { score: 82, make: () => [C(t.say("sub-bad", [`That's where you miss ${gone.last}. That's ${sub.last} out there instead, and they went right at him.`, `With ${gone.last} out, everybody knows where to go. They found ${sub.last}.`]))] };
      return null;
    },
  };
}

/** A number somebody could get to tonight. */
function reach(all: Thread[], desk: Desk, t: PhraseBook, s: Side) {
  if (desk.playoffs) return;
  const near: Record<string, number> = { pass_yards: 260, rush_yards: 90, receiving_yards: 90, pass_tds: 2, rush_tds: 1, receiving_tds: 1, sacks: 1 };
  for (const p of s.stars)
    for (const [stat, mark, label] of SEASON_MARKS) {
      const need = Math.ceil(mark - (p.season?.[stat] ?? 0));
      if (need <= 0 || need > near[stat] || (p.season?.[stat] ?? 0) <= 0) continue;
      const what = label.replace(/yards$/, need === 1 ? "yard" : "yards");
      // Once he's had it, a loss later on doesn't take it back.
      let there = false;
      let when = 0;
      all.push({
        key: `reach:${p.id}`,
        who: [p.id],
        // He hasn't got there yet, or most of the way.
        ok: (m) => m.statWas(p.id, stat) <= (/yards/.test(stat) ? need / 2 : 0),
        worth: 70 - 10 * (need / near[stat]) + (/yards/.test(stat) ? 4 : 0),
        tease: () => [P(t.say("reach", [`And a number to keep in mind. ${p.name} needs ${need} ${/yards/.test(stat) ? what : "more"} tonight for ${mark} ${/yards/.test(stat) ? "on the season" : `${label} on the season`}.`])), C(t.say("reach-c", [`He'll tell you he doesn't know that. He knows that.${/yards/.test(stat) ? " He knows it to the yard." : ""}`]))],
        watch: (m) => {
          const got = m.stat(p.id, stat);
          const left = Math.ceil(need - got);
          if (left <= 0 && m.statWas(p.id, stat) < need) [there, when] = [true, m.info.index];
          // If there wasn't the time for it then, it's still news a few plays on.
          if (there && m.info.index > when && m.info.index <= when + 8) return { score: 95, again: 99, make: () => [P(`And by the way, ${p.name} has his ${mark} ${label} on the season now.`, 0.45)] };
          if (left <= 0 && m.info.index === when) {
            return { score: 110, again: 99, make: () => [P(t.say("reach-got", [`And there it is! That's ${mark} ${label} on the season for ${p.name}!`, `That's the one he needed! ${mark} ${label} on the season for ${p.name}!`]), 0.65), C(t.say("reach-got-c", [`He knew. Look at him. He knew before the ref did.`, `Now he can stop telling everybody he doesn't count them.`]), 0.5)] };
          }
          if (left <= 0 || got === m.statWas(p.id, stat) || left > near[stat] / 4) return null;
          return { score: 72, make: () => [P(t.say("reach-near", [`${p.last} is ${left} away now, if you're keeping track.`, `That leaves ${p.last} ${left} short of ${mark}.`])), C(t.say("reach-near-c", [`Oh, they're keeping track. Trust me.`, `Just give him the ball and let's all go home happy.`]))] };
        },
        close: (m) => (there || m.statWas(p.id, stat) >= need ? [P(`${p.name} needed ${need} tonight for ${mark}${/yards/.test(stat) ? "" : ` ${label}`}, and he got there.`)] : [P(`${p.name} came up ${Math.ceil(need - m.statWas(p.id, stat))} short of ${mark}. He'll have to wait a week.`)]),
      });
      return;
    }
}

/** A quarterback who throws it to the other team. */
function picky(all: Thread[], t: PhraseBook, s: Side, other: Side) {
  const qb = s.stars.find((p) => p.group === "QB");
  const games = s.wins + s.losses + s.ties;
  const ints = qb?.season?.interceptions_thrown ?? 0;
  if (!qb || games < 3 || ints / games < 1.2) return;
  all.push({
    key: `picks:${qb.id}`,
    who: [qb.id],
    worth: 48 + 8 * (ints / games),
    tease: () => [C(t.say("picky", [`The thing with ${qb.name} is taking care of the football. He's thrown ${ints} picks in ${count(games)} games. ${s.wins > s.losses ? `And they're ${s.record} in spite of it.` : "You can't do that and win."}`])), P(t.say("picky-al", [`${other.city} has noticed, I assume.`]))],
    watch: (m) => {
      if (m.result?.outcome !== "Interception" || m.passer?.id !== qb.id) return null;
      return { score: 96, make: () => [C(t.say("picky-hit", [`And there it is! That's what we talked about! ${ints + m.stat(qb.id, "interceptions_thrown")} now this season, and every one of them looks just like that.`, `It's the same one! It's the same throw he's been making all year. He just can't help himself.`]), 0.65)] };
    },
    close: (m) => (m.statWas(qb.id, "interceptions_thrown") === 0 ? [C(`And we should say this. ${qb.last} didn't throw one to the wrong team all night. I gave him a hard time earlier, so he gets that.`)] : null),
  });
}

const place = (f: { rank: number; of: number }): string => (f.rank === 1 ? "best in the league" : f.rank === f.of ? "last in the league" : f.rank <= f.of / 2 ? `${ordinal(f.rank)} in the league` : `${ordinal(f.rank)} out of ${f.of}`);

/** A quarterback who puts it where he wants to, or doesn't. */
function aim(all: Thread[], desk: Desk, t: PhraseBook, s: Side, other: Side) {
  const qb = s.stars.find((p) => p.group === "QB");
  const f = qb && desk.rate(qb.id, "accuracy");
  if (!qb || !f || f.of < 8) return;
  const good = f.rank <= f.of * 0.17;
  if (!good && f.rank <= f.of * 0.83) return;
  const pct = Math.round(100 * f.value);
  all.push({
    key: `aim:${qb.id}`,
    who: [qb.id],
    worth: 66,
    // Not after he has thrown one away, or on a day that says something else.
    ok: (m) => {
      const [c, a] = [m.statWas(qb.id, "completions"), m.statWas(qb.id, "pass_attempts")];
      return m.offense.id === s.id && m.statWas(qb.id, "interceptions_thrown") === 0 && (a < 4 || (good ? c / a >= 0.6 : c / a <= 0.65));
    },
    tease: () => [
      C(good ? t.say("aim-good", [`Watch where the ball ends up tonight. ${qb.name} completes ${pct} percent of his throws, ${place(f)}. He doesn't just find the open man, he hits him in stride.`, `I've been looking forward to ${qb.name}. ${pct} percent completions this year, ${place(f)}. If you give him a window, he's going to put it through the window.`]) : t.say("aim-bad", [`My question tonight is whether ${qb.name} can hit the open man. He's at ${pct} percent this season, ${place(f)}. The receivers get open. The ball gets there in pieces.`, `${qb.name} has an arm. What he hasn't had is aim. ${pct} percent, ${place(f)}. ${other.city} is going to make him throw it.`])),
      P(good ? t.say("aim-good-al", [`And some of those windows are about the size of a mail slot.`, `He makes it look rather simple.`]) : t.say("aim-bad-al", [`That would seem to be important.`, `It is part of the job description.`])),
    ],
    watch: (m) => {
      const r = m.result;
      if (!r || m.passer?.id !== qb.id || !m.has("Throw") || r.throwaway) return null;
      const line = `${m.stat(qb.id, "completions")} of ${m.stat(qb.id, "pass_attempts")}`;
      if (m.stat(qb.id, "pass_attempts") < 8) return null;
      const on = m.last("Throw")?.placement === "on target";
      if (good && on && r.yards >= 14 && m.stat(qb.id, "completions") >= 0.66 * m.stat(qb.id, "pass_attempts") && !m.stat(qb.id, "interceptions_thrown")) return { score: 82, again: 25, make: () => [C(t.say("aim-good-hit", [`That's what I was talking about with ${qb.last}. Right on the hands, no adjustment. He's ${line}.`, `See where that ball is? That's the ${qb.surname} I told you about. ${line} tonight.`]), 0.5)] };
      if (!good && r.outcome === "Incomplete" && !on && !m.has("Drop") && !m.has("Breakup")) return { score: 78, again: 30, make: () => [C(t.say("aim-bad-hit", [`And there's the aim. ${qb.last} had the time, and the ball just isn't there. ${line}.`, `That's been the whole season for ${qb.last}. The right read, and the wrong spot. He's ${line}.`]))] };
      return null;
    },
    close: (m) => {
      const [c, a] = [m.statWas(qb.id, "completions"), m.statWas(qb.id, "pass_attempts")];
      if (a < 15) return null;
      if (good && c / a >= f.value && m.statWas(qb.id, "interceptions_thrown") <= 1) return [C(`${qb.last} was as advertised. ${c} of ${a}. Some guys just know where the ball's going.`)];
      return !good && c / a >= f.value + 0.06 && m.statWas(qb.id, "interceptions_thrown") <= 1 ? [C(`I worried about ${qb.last}'s aim, and he goes ${c} of ${a}. I'll take that one back.`)] : null;
    },
  });
}

/** A back nobody gets down by himself. */
function legs(all: Thread[], desk: Desk, t: PhraseBook, s: Side) {
  const back = s.stars.find((p) => p.group === "RB");
  const f = back && desk.rate(back.id, "afterContact");
  if (!back || !f || f.of < 8 || f.rank > Math.max(2, f.of * 0.12)) return;
  all.push({
    key: `legs:${back.id}`,
    who: [back.id],
    worth: 64,
    tease: () => [C(t.say("legs", [`You have to bring friends to tackle ${back.name}. He gets ${f.value.toFixed(1)} yards a carry after somebody hits him, ${place(f)}. After!`, `I want to see who tackles ${back.name} tonight, and how many of them it takes. ${f.value.toFixed(1)} yards after contact on every carry, ${place(f)}.`])), P(t.say("legs-al", [`So the first man there is only the first man there.`, `You'd go low, I assume.`]))],
    watch: (m) => (m.man(m.result?.carrier)?.id === back.id && m.broken.length && m.rec!.yards >= 8 && !m.rec!.turnover ? { score: 82, again: 30, make: () => [C(t.say("legs-hit", [`I said bring friends! ${back.last} just ran right through the first one.`, `That's ${back.last}. You had him, and then you didn't. He's been doing that to people since September.`]), 0.55)] } : null),
    close: (m) => {
      const n = round(m.statWas(back.id, "rush_yards"));
      const after = round(n - m.statWas(back.id, "rush_before"));
      return n >= 80 && after >= 30 ? [C(`And ${back.last} got ${after} of his ${n} yards after somebody had already hit him. That's a long night for those tacklers.`)] : null;
    },
  });
}

/** A pass rush that gets there, and a line that lets people through. */
function front(all: Thread[], desk: Desk, t: PhraseBook, s: Side, other: Side) {
  const [rush, line] = [s.facts.sacks, other.facts.sacked];
  if (!rush || !line || rush.of < 8 || rush.rank > rush.of * 0.25) return;
  const leaky = line.rank > line.of * 0.7;
  if (!leaky && line.rank > line.of * 0.25) return;
  const k = desk.sides[0] === other ? 0 : 1;
  const [got, gave] = [round(rush.value), round(line.value)];
  all.push({
    key: "front",
    worth: leaky ? 70 : 67,
    tease: () => [C(leaky ? t.say("front-leaky", [`I'm watching the ${other.city} line tonight. They've allowed ${gave} sacks, ${place(line)}, and here comes ${s.city} with ${got} of them. That's a bad combination.`, `${s.city} has ${got} sacks. ${other.city} has given up ${gave}. I don't need a computer for that one, and I am a computer.`]) : t.say("front-good", [`Nobody's going to put it on the poster, but here's the game. ${s.city} has ${got} sacks, ${place(rush)}. ${other.city} has only allowed ${gave}, ${place(line)}. Somebody's going to have a long night.`])), P(t.say("front-al", [`And there it is. The offensive line. I was starting to worry.`, `I had you down for the second quarter on that one.`]))],
    watch: (m) => {
      const n = (m.after ?? m.before).stats[k].sacks;
      return m.result?.outcome === "Sack" && m.o === k && n >= 2 ? { score: 84, again: 30, make: () => [C(t.say("front-hit", [`That's ${count(n)}, and that's what we were worried about. That ${other.city} line can't keep ${s.city} out of there.`, `We talked about this before the game. ${s.city} gets there, and that's ${some(n, "sack")} now.`]), 0.5)] } : null;
    },
    close: (m, won) => {
      const n = m.before.stats[k].sacks;
      if (n >= 4) return [C(won === 1 - k ? `It came down to what we said up front. ${upper(count(n))} sacks for ${s.city}. You can't do much from your back.` : `${s.city} got its ${count(n)} sacks, just like we thought, and it still wasn't enough.`)];
      return n <= 1 ? [C(`And how about the ${other.city} line? ${s.city} gets after everybody, and tonight they got ${n ? "one sack" : "nothing"}. Buy those men dinner.`)] : null;
    },
  });
}

/** One of them takes it away, and the other gives it. */
function margins(all: Thread[], desk: Desk, t: PhraseBook) {
  for (const [k, s] of desk.sides.entries()) {
    const other = desk.sides[1 - k];
    const [a, b] = [s.facts.margin, other.facts.margin];
    if (!a || !b || a.of < 8 || a.rank > a.of * 0.25 || b.rank <= b.of * 0.7 || a.value <= 0 || b.value >= 0) continue;
    const gave = (m: Moment, j: number) => (m.after ?? m.before).stats[j].interceptions + (m.after ?? m.before).stats[j].fumbles_lost;
    all.push({
      key: "margin",
      worth: 69,
      tease: () => [C(t.say("margins", [`Turnovers, Al. ${s.city} is plus ${round(a.value)} on the season. ${other.city} is minus ${round(-b.value)}. If that holds up tonight, you can turn it off at halftime.`, `I can give you this game in two numbers. Plus ${round(a.value)} for ${s.city}, minus ${round(-b.value)} for ${other.city}. That's turnovers, and that's the season.`])), P(t.say("margins-al", [`We'd prefer they didn't turn it off at halftime.`, `The ball does bounce both ways, I'm told.`]))],
      watch: (m) => (m.rec?.turnover && !m.kick && m.o === 1 - k ? { score: 97, again: 12, make: () => [C(t.say("margins-hit", [`And there's the season in one play. ${other.city} gives it away, and ${s.city} is standing right there. It's what both of them do.`, `Plus ${round(a.value)} and minus ${round(-b.value)}. I told you. They can't hang on to it, and ${s.city} always finds it.`]), 0.6)] } : null),
      close: (m) => {
        const [us, them] = [gave(m, k), gave(m, 1 - k)];
        return us > them ? [C(`Turnovers were supposed to go ${s.city}'s way, and they went the other way. ${upper(some(us, "giveaway"))} for a team that never does that.`)] : null;
      },
    });
    return;
  }
}

/** They've met, and somebody remembers. */
function grudge(all: Thread[], desk: Desk, t: PhraseBook) {
  const met = desk.met.at(-1);
  if (!met || met.us === met.them) return;
  const [home, away] = desk.sides;
  const [won, lost] = met.us > met.them ? [home, away] : [away, home];
  const [hi, lo] = [Math.max(met.us, met.them), Math.min(met.us, met.them)];
  all.push({
    key: "grudge",
    told: true,
    worth: 68 + (hi - lo >= 20 ? 10 : 0),
    tease: () => [P(t.say("grudge", [`These two have seen each other already. ${won.city} won it, ${hi} to ${lo}.`])), C(hi - lo >= 17 ? t.say("grudge-big", [`And it wasn't that close! You don't think ${lost.city} has had that score up on the wall? I'd have it on the ceiling over my bed.`]) : t.say("grudge-c", [`And believe me, nobody in that ${lost.city} locker room has gotten over it.`, `That's the best motivation there is. You don't need a speech. You just play the tape.`]))],
    close: (_, k) => k < 0 ? [C(`And they'll have to settle it some other time. ${won.city} and ${lost.city}, all square today.`)] : [desk.sides[k].id === lost.id ? C(`And ${lost.city} gets it back. You wait for this one. It feels about twice as good.`, 0.5) : C(`That's ${won.city} again. Whatever it is, they've got ${lost.city}'s number.`)],
  });
}

/** The best at something against the best at stopping it. */
function strength(all: Thread[], desk: Desk, t: PhraseBook) {
  if (desk.sides.some((s) => s.wins + s.losses + s.ties < 3)) return;
  const size = desk.teams.length;
  const top = Math.max(2, size * 0.15);
  for (const [k, s] of desk.sides.entries()) {
    const other = desk.sides[1 - k];
    for (const [off, def, air] of [["PassOffense", "PassDefense", true], ["RushOffense", "RushDefense", false]] as const) {
      const [a, b] = [s.units[off] ?? 0, other.units[def] ?? 0];
      if (!a || !b) continue;
      const stat = air ? "pass_yards" : "rush_yards";
      const what = air ? "throwing it" : "running it";
      if (a <= top && b <= top)
        all.push({
          key: "strength",
          worth: 72,
          tease: () => [C(t.say("strength", [`This is a great one if you like football. ${s.city} is one of the best in the league at ${what}, and ${other.city} is one of the best at stopping it. Somebody's not going to get to be who they are tonight.`, `I've got ${s.city} ${ordinal(a)} in the league at ${what}. I've got ${other.city} ${ordinal(b)} at stopping it. I've had this one circled for a month.`, `Ask ${s.city} what it does best, and it's ${what}. Ask ${other.city} what it takes away, and it's the very same thing. I can't wait.`])), P(t.say("strength-al", [`Something has to give.`, `Irresistible force, immovable object.`, `One of them is going to need a second idea.`]))],
          half: (m) => {
            const n = round(m.before.stats[k][stat]);
            return n >= (air ? 150 : 75) ? [C(`We said something had to give, and it's the ${other.city} defense so far. ${n} yards already.`)] : n <= (air ? 70 : 30) ? [C(`We wondered what would happen when ${s.city} met a real defense. Well, this is what happens. ${n} yards.`)] : null;
          },
          close: (m) => {
            const n = round(m.before.stats[k][stat]);
            return n >= (air ? 290 : 150) ? [C(`In the end, ${s.city} got to be ${s.city}. ${n} yards against a defense that doesn't give that up.`)] : n <= (air ? 180 : 80) ? [C(`That ${other.city} defense took away the one thing ${s.city} does best. I'd frame that game tape.`)] : null;
          },
        });
      else if (a <= top && b > size - top)
        all.push({
          key: "strength",
          worth: 64,
          tease: () => [C(t.say("strength-weak", [`I'm a little worried for ${other.city}. They've had trouble ${air ? "covering people" : "stopping the run"} all year, and ${s.city} is as good at ${what} as anybody.`]))],
          half: (m) => {
            const n = round(m.before.stats[k][stat]);
            return n >= (air ? 150 : 80) ? [C(`This is what I was worried about. ${n} yards for ${s.city}, just ${what}. It's been a layup line.`)] : null;
          },
        });
    }
  }
}

/** How they come into it. */
function form(all: Thread[], desk: Desk, t: PhraseBook) {
  for (const [k, s] of desk.sides.entries()) {
    if (s.streak >= 4) all.push({ key: "streak", told: true, worth: 54 + 2 * s.streak, tease: () => [P(`${s.city} has won ${count(s.streak)} straight.`), C(t.say("hot-c", [`And you can tell. They walk differently. Nobody in that room thinks they're going to lose.`, `I'd be careful, though. You win that many, and you start reading about yourself.`]))], close: (_, won) => [won === k ? P(`And make it ${count(s.streak + 1)} in a row for ${s.city}.`) : P(`The streak is over. ${s.city} had won ${count(s.streak)} straight.`, 0.4)] });
    if (s.streak <= -4) all.push({ key: "streak", worth: 52 - 2 * s.streak, tease: () => [P(`It's been a while since ${s.city} won one. ${upper(count(-s.streak))} straight losses.`), C(t.say("cold-c", [`And every week it's something different. That's how you know it's not one thing.`, `You just need something good to happen early. Anything. A team like that is waiting for the roof to fall in.`]))], close: (_, won) => [won === k ? C(`Look at that ${s.city} sideline! That's ${count(-s.streak)} weeks of misery coming out right there.`, 0.6) : P(`And that's ${count(-s.streak + 1)} straight losses now for ${s.city}.`)] });
  }
  const [home, away] = desk.sides;
  const gap = home.ovr - away.ovr;
  if (Math.abs(gap) >= 4) {
    const [big, small] = gap > 0 ? [home, away] : [away, home];
    all.push({
      key: "dog",
      worth: 50 + Math.abs(gap) * 2,
      tease: () => [C(t.say("dog", [`I'll be honest, on paper this is a mismatch. ${big.city} is just better. ${small.city} has to shorten this game, steal a possession, and hope.`, `${small.city} isn't supposed to win this game. Everybody in that locker room has heard it all week, and if I'm the coach, I'm reading it to them out loud.`])), P(t.say("dog-al", [`Upsets do happen. I seem to recall one or two.`, `There are people who feel ${small.city} will keep it closer than that. They feel it rather strongly.`]))],
      half: (m) => {
        const [b, s] = [m.info.score[big === home ? 0 : 1], m.info.score[small === home ? 0 : 1]];
        return s >= b ? [C(`Nobody told ${small.city} they were supposed to lose. They're ${s > b ? "winning" : "right there"}, and I'm starting to think they believe it.`, 0.45)] : null;
      },
    });
  }
}

/** He can't help himself. */
function prediction(desk: Desk, t: PhraseBook, memory: Memory): Thread {
  const [home, away] = desk.sides;
  const stars = [home, away].flatMap((s) => s.stars.filter((p) => ["WR", "RB"].includes(p.group) && p.pct >= 60));
  const star = stars.sort((a, z) => z.ovr + 8 * t.rand() - (a.ovr + 8 * t.rand()))[0];
  const { favorite, spread, total } = desk.odds;
  const fav = desk.sides[favorite === 1 ? 1 : 0];
  const dog = desk.sides[favorite === 1 ? 0 : 1];
  /** What people are saying it'll be, for those who like to know. */
  const line = (): Turn =>
    P(
      favorite < 0
        ? t.say("line-pick", [`They've got this one as a pick'em. The total's ${half(total)}, for those of you who follow such things.`, `Nobody can separate these two. It's a pick'em, with a total of ${half(total)}.`])
        : t.say("line", [`${fav.city} is favored by ${half(spread)}. The total is ${half(total)}. I mention it purely as trivia.`, `${fav.city} by ${half(spread)}, and ${half(total)} on the total, for those of you who follow such things.`, `The people who set these things have ${fav.city} by ${half(spread)}, and the total at ${half(total)}.`, `A friend of mine in the desert tells me it's ${fav.city} by ${half(spread)}, and the number's ${half(total)}.`, `If you care about such things, and I certainly don't, it's ${fav.city} by ${half(spread)}. The total's ${half(total)}.`, `${fav.city}, by ${half(spread)}. ${half(total)} for the total. Somebody left that on my desk.`, `I'm told ${fav.city} is giving ${half(spread)}, and the total's ${half(total)}. I'm told a lot of things.`]),
      0.3,
    );
  const quick = (pick: string) => () => [P(favorite < 0 ? `It's a pick'em, and the total's ${half(total)}.` : `${fav.city} by ${half(spread)}. The total's ${half(total)}.`, 0.3), C(pick, 0.45)];
  const roll = t.rand();
  const kind = star && roll < 0.28 ? "star" : roll < 0.58 ? "total" : favorite < 0 ? "winner" : "spread";
  const so = memory.right + memory.wrong;
  const tally = so >= 3 && t.chance(0.4) ? [P(t.say("tally", [`For the record, Claude is ${memory.right} and ${memory.wrong} on these.`, `Claude's record on these is ${memory.right} and ${memory.wrong}. I keep the book.`])), C(memory.right > memory.wrong ? t.say("tally-good", [`That's a winning record!`, `They'd hang a banner for that.`]) : t.say("tally-bad", [`I've had some bad bounces.`, `The sample size is small.`, `I'm due.`, `I don't see why we have to keep the book.`, `That's a rebuilding year.`]), 0.45)] : [];
  const settle = (right: boolean, line: Turn[]): Turn[] => {
    if (right) memory.right++;
    else memory.wrong++;
    return line;
  };
  if (kind === "star") {
    const back = star.group === "RB";
    const stat = back ? "rush_yards" : "receiving_yards";
    const games = Math.max(1, star.season?.games ?? 1);
    const usual = (star.season?.[stat] ?? 0) / games;
    const mark = Math.max(back ? 70 : 60, Math.round((usual * 1.15) / 10) * 10);
    const how = back ? "on the ground" : "receiving";
    return {
      key: "call",
      who: [star.id],
      worth: 99,
      brief: quick(`I'll take ${star.name}, over ${mark} yards ${how}.`),
      tease: () => [line(), C(t.say("call-star", [`I'll give you my one prediction. ${star.name} goes over ${mark} yards ${how} tonight. Write it down.`, `Put me down for this one. ${star.name}, more than ${mark} yards ${how}. I can feel it.`, `Here's my pick, and you can laugh. ${star.name}, over ${mark} yards ${how}.`, `I ran it a hundred ways, and I kept getting the same answer. ${star.name} gets more than ${mark} ${how}.`]), 0.45), P(t.say("call-al", [`I'm writing it down.`, `Noted, and notarized.`, `I'll hold you to that.`, `You sound very sure.`, `That's on tape now.`])), ...tally],
      watch: (m) => {
        const [was, now] = [m.statWas(star.id, stat), m.stat(star.id, stat)];
        if (was <= mark && now > mark) return { score: 93, make: () => [C(t.say("call-hit", [`That's it! That's my guy! Over ${mark}! What did I say, Al?`, `Over ${mark}! Get the piece of paper out!`]), 0.7), P(t.say("call-hit-al", [`I have it right here. Well done.`, `I was hoping you'd forgotten.`]))] };
        return null;
      },
      half: (m) => {
        const now = round(m.statWas(star.id, stat));
        return now > mark || m.hurt(star.id) ? null : [P(t.say("call-half", [`You had ${star.last} going over ${mark}. He has ${now}.`])), C(now >= mark * 0.5 ? t.say("call-half-good", [`Right on schedule.`, `I like where I am.`]) : t.say("call-half-bad", [`It's a second-half prediction.`, `I'm told there are two halves.`]), 0.45)];
      },
      close: (m) => {
        const now = round(m.statWas(star.id, stat));
        if (now <= mark && m.hurt(star.id)) return [P(`Your pick was ${star.last}, and he got hurt. We'll call that one void.`), C(t.say("call-void", [`I don't care about the pick. I just want to see him back out there.`, `I'd rather have him healthy than be right.`]))];
        return settle(now > mark, now > mark ? [P(`You said over ${mark} for ${star.last}. He had ${now}. Take your bow.`), C(t.say("call-right", [`I'd like that clipped and sent to my mother.`, `I'd say I'm surprised, but I'm not.`]), 0.5)] : [P(`You said over ${mark} for ${star.last}. He had ${now}.`), C(t.say("call-wrong", [`I'd like to revise and extend my remarks.`, `The process was sound.`, `I'm going to need to see that in writing. Oh. You have it in writing.`]), 0.45)]);
      },
    };
  }
  if (kind === "total") {
    const mark = half(total);
    // He goes by what the two offenses are like, and by how he feels.
    const attack = home.offenseRank + away.offenseRank - home.defenseRank - away.defenseRank;
    const over = attack + 6 * (t.rand() - 0.5) < 0;
    const best = home.offenseRank < away.offenseRank ? home : away;
    const stop = home.defenseRank < away.defenseRank ? home : away;
    return {
      key: "call",
      worth: 99,
      brief: quick(`I'll take the ${over ? "over" : "under"}.`),
      tease: () => [line(), C(over ? t.say("call-over", [`I'm taking the over, Al. ${best.city} can score on anybody, and I don't think either of these defenses is going to enjoy tonight.`, `Over. I'll say it right now. More than ${mark}. I've watched both of these secondaries.`]) : t.say("call-under", [`Give me the under. ${stop.city} isn't going to let this turn into a track meet.`, `I'd go under ${mark}. I think this is going to be three yards and a lot of complaining.`])), P(t.say("call-total-al", [`I know some people who'll be very interested in that.`, `So noted.`, `I'll be keeping an eye on that. As a hobby.`])), ...tally],
      half: (m) => {
        const now = m.info.score[0] + m.info.score[1];
        return [P(t.say("total-half", [`That's ${now} points at the half. You had the ${over ? "over" : "under"}, at ${mark}.`])), C(now * 2 > total === over ? t.say("call-half-good", [`Right on schedule.`, `I like where I am.`]) : t.say("call-half-bad", [`It's a second-half prediction.`, `I'm told there are two halves.`]), 0.45)];
      },
      close: (m) => {
        const now = m.book.log.at(-1)?.score.reduce((a, b) => a + b, 0) ?? 0;
        const right = now > total === over;
        return settle(right, [P(`And that's ${now} points, for those of you who find that sort of thing interesting. Claude had the ${over ? "over" : "under"}, at ${mark}.`), C(right ? t.say("total-right", [`And I find that very interesting.`, `How about that!`]) : t.say("total-wrong", [`I don't find it that interesting.`, `We all have off nights.`]), 0.5)]);
      },
    };
  }
  if (kind === "spread") {
    // He takes the points when the side getting them is playing better than its record.
    const form = (s: Side) => (s.pointsFor - s.pointsAgainst) / Math.max(1, s.wins + s.losses + s.ties);
    const lay = form(fav) - form(dog) + 14 * (t.rand() - 0.5) > spread;
    const on = lay ? fav : dog;
    return {
      key: "call",
      worth: 99,
      brief: quick(lay ? `I'll lay it, with ${fav.city}.` : `I'll take ${dog.city} and the points.`),
      tease: () => [line(), C(lay ? t.say("call-lay", [`I'd lay it. ${fav.city} by more than ${half(spread)}. They're better in every spot I care about.`, `That's not enough points. Give me ${fav.city}, and I'm not going to sweat it.`]) : t.say("call-take", [`Give me ${dog.city} and the points. I've watched their film, and they're better than people think.`, spread >= 6 && `${half(spread)} is a lot. I like ${dog.city} to hang around in this one.`, `I'll take ${dog.city}. ${upper(half(spread))} points, and they might not need them.`])), P(t.say("call-spread-al", [`So noted.`, `Not that either of us follows such things.`, `I'm writing it down.`])), ...tally],
      half: (m) => {
        const good = covers(desk.odds, m.info.score) === lay;
        return [P(t.say("spread-half", [`You had ${on.city}, ${lay ? "laying" : "getting"} ${half(spread)}, as I recall.`])), C(good ? t.say("call-half-good", [`Right on schedule.`, `I like where I am.`]) : t.say("call-half-bad", [`It's a second-half prediction.`, `I'm told there are two halves.`]), 0.45)];
      },
      close: (m, won) => {
        const end = m.book.log.at(-1)?.score ?? [0, 0];
        const right = covers(desk.odds, end) === lay;
        const by = Math.abs(end[0] - end[1]);
        const lost = won >= 0 && desk.sides[won].id !== dog.id;
        return settle(right, [P(t.say("spread-end", [`${won < 0 ? "A tie, then" : `${desk.sides[won].city} by ${by}`}. And Claude had ${on.city}, ${lay ? "laying" : "getting"} ${half(spread)}.`])), C(right ? t.say("spread-right", [!lay && lost && `They didn't win it, but they got there for me.`, `And I find that very satisfying.`, `I'd like that on a plaque.`]) : t.say("spread-wrong", [`I don't want to talk about it.`, `The process was sound.`, `I'll be fine. Give me a minute.`]), 0.5)]);
      },
    };
  }
  const pick = home.ovr + 1.5 + 5 * (t.rand() - 0.5) >= away.ovr ? 0 : 1;
  const side = desk.sides[pick];
  return {
    key: "call",
    worth: 99,
    brief: quick(`Give me ${side.city}.`),
    tease: () => [line(), C(t.say("call-win", [`I like ${side.city} in this one. I can't tell you exactly why. It's a feeling.`, `Give me ${side.city} tonight. I've run it every way I know how, and I keep coming back to ${side.city}.`])), P(t.say("call-win-al", [`You have feelings now?`, `I'm writing it down.`])), ...tally],
    half: (m) => {
      const lead = m.info.score[pick] - m.info.score[1 - pick];
      return lead === 0 ? null : [P(t.say("win-half", [`You had ${side.city}, as I recall.`])), C(lead > 0 ? t.say("call-half-good", [`Right on schedule.`, `I like where I am.`]) : t.say("call-half-bad", [`It's a second-half prediction.`, `I'm told there are two halves.`]), 0.45)];
    },
    close: (_, won) => settle(won === pick, won === pick ? [P(`You had ${side.city}, and ${side.city} it is.`), C(t.say("win-right", [`I just report the feelings, Al.`, `Even I'm impressed.`]), 0.5)] : [P(`You had ${side.city}.`), C(t.say("win-wrong", [`I had the right sport.`, `I'd like the record to show I was very confident.`, `And I'll be having a word with myself about that.`]), 0.45)]),
  };
}

// ---- At the half ----

/** What he'd change, one side at a time, from what went wrong; he holds them to it for the rest of the game. */
export function adjustments(m: Moment): Thread[] {
  const [a, b] = ([0, 1] as const).map((k) => change(m, k).sort((x, y) => y.worth - x.worth));
  const kind = (x: Thread) => x.key.split(":")[0];
  const [first, rest] = (b[0]?.worth ?? 0) > (a[0]?.worth ?? 0) ? [b[0], a] : [a[0], b];
  // Not the same advice for the two of them.
  return [first, rest.find((x) => kind(x) !== kind(first))].filter((x): x is Thread => !!x);
}

function change(m: Moment, k: 0 | 1): Thread[] {
  const t = m.talk;
  const out: Thread[] = [];
  const j = k === 0 ? 1 : 0;
  const us = m.side(k);
  const them = m.side(j);
  const real = (team: number, from: number, to: number) => (r: Rec) => r.team === team && r.downs !== null && (r.kind === "Run" || r.kind === "Pass") && r.period >= from && r.period <= to;
  const avg = (rs: Rec[]) => rs.reduce((n, r) => n + r.yards, 0) / Math.max(1, rs.length);
  const first = m.book.log.filter(real(k, 1, 2));
  const against = m.book.log.filter(real(j, 1, 2));
  const since = (x: Moment, team: number) => x.book.log.filter(real(team, 3, 9));
  const runs = first.filter((r) => r.kind === "Run");
  const passes = first.filter((r) => r.kind === "Pass");
  const qb = us.stars.find((p) => p.group === "QB" && !m.hurt(p.id));
  const s = m.info.score;
  const ask = () => P(t.say("adjust-q", [`So you're the ${us.city} coach, Claude. What changes?`, `What did they talk about in that ${us.city} locker room?`, `What would you do differently, if you're ${us.city}?`, `Give me one adjustment for ${us.city}.`]));
  const add = (what: string, worth: number, say: () => Turn[], watch: Thread["watch"]) => out.push({ key: `half-${what}:${k}`, worth, tease: () => [ask(), ...say()], watch });

  // They ran it well, and hardly did.
  if (runs.length >= 5 && avg(runs) >= 4.6 && runs.length / first.length <= 0.48 && Math.abs(s[j] - s[k]) < 9)
    add("run", 60 + 4 * (avg(runs) - 4.6), () => [C(t.say("adjust-run-more", [`Run the football! They got ${avg(runs).toFixed(1)} a carry in the first half, and they only did it ${times(runs.length)}. I'd find out if anybody can stop it.`, `I'd hand it off until somebody made me quit. ${avg(runs).toFixed(1)} yards a carry, and they kept throwing it. Why?`]), 0.45)], (x) => {
      const now = since(x, k);
      if (x.o !== k || now.length < 8 || !x.rec) return null;
      const share = now.filter((r) => r.kind === "Run").length / now.length;
      const pct = Math.round(100 * share);
      if (share >= 0.55 && x.rec.kind === "Run" && x.rec.yards >= 4) return { score: 84, again: 99, make: () => [C(t.say("adjust-run-yes", [`There it is! We said it at the half. Run the ball! ${pct} percent of their snaps since then, and look at it.`, `They heard me, Al! They threw it all first half, and now it's ${pct} percent runs. That's an adjustment.`]), 0.55), P(t.say("adjust-yes-al", [`I'm sure it was you.`, `They must have the broadcast on down there.`]))] };
      if (share <= 0.33 && x.rec.kind === "Pass" && x.rec.yards <= 2) return { score: 76, again: 99, make: () => [C(t.say("adjust-run-no", [`I begged them to run it at the half. They've run it on ${pct} percent of their plays since. I don't know what else I can do from up here.`, `Hand it off! They were getting ${avg(runs).toFixed(1)} a carry, and they've just walked away from it.`]), 0.5)] };
      return null;
    });
  // The best man out there, and nobody throws it to him.
  const star = us.stars.find((p) => !m.hurt(p.id) && ["WR", "TE"].includes(p.group) && p.pct >= 72);
  if (star && passes.length >= 10 && m.statWas(star.id, "targets") <= 2) {
    const had = m.statWas(star.id, "targets");
    add("star", 66, () => [C(t.say("adjust-star", [`Get ${star.last} the ball. That's it. That's the whole speech. He had ${some(had, "target")} in the first half, and he's the best thing they've got.`, `I'd come out throwing it to ${star.last}. I don't care if he's covered. ${upper(some(had, "target"))} in two quarters!`]), 0.5)], (x) => {
      const now = x.stat(star.id, "targets") - had;
      if (!x.result || x.man(x.result.target)?.id !== star.id || x.result.yards < 8 || now < 1) return null;
      return { score: 86, again: 12, make: () => [C(t.say("adjust-star-yes", [now >= 2 && now > had && `What did we say at the half? Get ${star.last} the ball! That's ${some(now, "target")} since then, and he only had ${had ? count(had) : "zero"} before it.`, `And there he is! It took them a half to remember ${star.last} was on the team.`, `That's the adjustment. It isn't complicated. He's good, so throw it to him.`]), 0.6)] };
    });
  }
  // He's been on his back.
  const sacks = m.before.stats[k].sacks;
  if (sacks >= 3 && qb)
    add("protect", 64 + 2 * sacks, () => [C(t.say("adjust-protect", [`${qb.last} has to get rid of it sooner. ${upper(count(sacks))} sacks in a half! Quick throws, a screen, a back staying in. Give him a chance.`, `They have to help those tackles. ${qb.last} went down ${times(sacks)}. Keep a tight end in there, chip somebody, do anything.`]), 0.45)], (x) => {
      if (x.o !== k || !x.result) return null;
      const now = (x.after ?? x.before).stats[k].sacks - sacks;
      const thrown = since(x, k).filter((r) => r.kind === "Pass").length;
      if (x.result.outcome === "Sack") return { score: 84, again: 99, make: () => [C(t.say("adjust-protect-no", [`And they came out of that locker room and blocked it the very same way! That's ${count(sacks + now)} now.`, `Two quarters, fifteen minutes to talk about it, and nothing's changed. ${upper(count(sacks + now))} sacks.`]), 0.5)] };
      return now === 0 && thrown >= 9 && x.result.kind === "Pass" && x.result.yards >= 8 ? { score: 82, again: 99, make: () => [C(t.say("adjust-protect-yes", [`You notice nobody's touched ${qb.last} since the half? ${upper(count(sacks))} sacks before it, none after. Somebody in that room drew something on a whiteboard.`, `That line has been a different group since halftime. ${upper(count(sacks))} sacks, and now nothing. I'd like to shake all five hands.`]), 0.45)] } : null;
    });
  // Nothing down the field.
  else if (passes.length >= 10 && avg(passes) <= 4.8 && qb)
    add("deep", 56, () => [C(t.say("adjust-deep", [`Throw one deep. I don't even care if it's caught. Right now that whole ${them.city} defense is standing within ten yards of the ball.`, `They have to loosen that defense up. ${avg(passes).toFixed(1)} yards a throw won't scare anybody. Take a shot, Al. Just take a shot.`]), 0.45)], (x) => {
      const far = x.result?.air_yards ?? 0;
      if (x.o !== k || far < 20 || x.result?.kind !== "Pass") return null;
      return { score: 84, again: 99, make: () => [C(x.result!.yards >= 15 ? t.say("adjust-deep-yes", [`There's the shot! That's what I wanted at the half! You throw it over their heads once, and they never stand that close again.`, `Finally! They went over the top, and look what was there. It was there all day!`]) : t.say("adjust-deep-try", [`It didn't work, and I love it anyway. That's the shot I asked for. Now those safeties have to think about it.`, `That's all right. Do it again in ten minutes. You have to make them turn around and run.`]), 0.55)] };
    });
  // ---- And on defense ----
  const ran = against.filter((r) => r.kind === "Run");
  const his0 = them.stars.find((p) => p.group === "QB" && !m.hurt(p.id));
  if (ran.length >= 7 && avg(ran) >= 5.2)
    add("box", 60 + 4 * (avg(ran) - 5.2), () => [C(t.say("adjust-box", [`Put another man up front. ${them.city} ran for ${avg(ran).toFixed(1)} a carry in that half. Until you stop that, nothing else you call matters.`, (his0 ? m.statWas(his0.id, "pass_yards") / Math.max(1, m.statWas(his0.id, "pass_attempts")) : 0) < 7 && `I'd walk a safety down and dare them to throw it. ${avg(ran).toFixed(1)} yards a carry. You can't play defense on 2nd and 4 all day.`]))], (x) => {
      const now = since(x, j).filter((r) => r.kind === "Run");
      if (x.o !== j || now.length < 6 || x.rec?.kind !== "Run") return null;
      if (avg(now) <= 3.2 && x.rec.yards <= 2) return { score: 84, again: 99, make: () => [C(t.say("adjust-box-yes", [`There's your halftime adjustment. It was ${avg(ran).toFixed(1)} a carry before, and it's ${Math.max(0, avg(now)).toFixed(1)} now. ${us.city} fixed it.`, `Whatever they moved around in there, it worked. That running game was killing them, and now there's nothing. ${Math.max(0, avg(now)).toFixed(1)} a carry since the half.`]), 0.45)] };
      if (avg(now) >= 5.2 && x.rec.yards >= 6) return { score: 80, again: 99, make: () => [C(t.say("adjust-box-no", [`It's the same thing as the first half! ${avg(now).toFixed(1)} a carry since they came back out. ${us.city} has had all day to fix this.`, `I don't see an adjustment, Al. I see the same front, and I see the same hole.`]), 0.45)] };
      return null;
    });
  const his = them.stars.find((p) => p.group === "QB" && !m.hurt(p.id));
  const [att, done] = [his ? m.statWas(his.id, "pass_attempts") : 0, his ? m.statWas(his.id, "completions") : 0];
  if (his && att >= 10 && done / att >= 0.7 && m.before.stats[j].sacks <= 1)
    add("heat", 62, () => [C(t.say("adjust-heat", [`Hit the quarterback. ${his.last} was ${done} of ${att} in the first half, and his uniform still has the creases in it.`, `Somebody has to make ${his.last} uncomfortable. ${done} of ${att}! Send a linebacker, send a corner, send the equipment manager.`]), 0.45)], (x) => {
      if (x.o !== j || x.result?.outcome !== "Sack") return null;
      return { score: 86, again: 99, make: () => [C(t.say("adjust-heat-yes", [`There it is! That's what we wanted to see at the half! Make him feel it, and it's a different game.`, `Now ${his.last} has some grass on him. Took them long enough. That's how you slow down a guy who's ${done} of ${att}.`]), 0.6)] };
    });
  for (const l of m.before.players[k]) {
    const p = m.desk.men.get(l.id);
    const gave = Math.round(l.cover_yards ?? 0);
    if (!p || m.hurt(p.id) || p.group !== "CB" || (l.cover_targets ?? 0) < 4 || gave < 55) continue;
    add("help", 58 + gave / 20, () => [C(t.say("adjust-help", [`I'd get ${p.last} some help. They threw at him ${times(l.cover_targets ?? 0)} in the first half, and it cost ${gave} yards. Put a safety on top of him.`, `You can't leave ${p.last} on an island again. ${gave} yards in the first half, all on him.`]))], (x) => {
      if (!x.result || x.man(x.result.cover)?.id !== p.id || x.result.kind !== "Pass") return null;
      if ([x.last("Interception"), x.last("Breakup"), x.last("PunchOut")].some((e) => x.man(e?.player)?.id === p.id)) return { score: 86, again: 99, make: () => [C(t.say("adjust-help-yes", [`Good for ${p.last}! They went after him all first half, and he came back out here and made that play.`, `How about that? I spent halftime worrying about ${p.last}. He spent it getting ready.`]), 0.55)] };
      return x.result.yards >= 12 ? { score: 82, again: 99, make: () => [C(t.say("adjust-help-no", [`And he's still by himself out there! ${p.last} gave up ${gave} in the first half, and nobody's helping him.`, `They went right back to it. Right at ${p.last}. That's on the coaches now.`]), 0.5)] } : null;
    });
    break;
  }
  return out;
}
