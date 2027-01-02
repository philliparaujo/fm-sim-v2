// What they talk about when the last play doesn't need explaining: the
// numbers behind the game, somebody having a better or a worse day than
// he usually does, how the draft looks by now, the rest of the league, the
// crowd, and themselves.
//
// The facts about the league are all from the desk and the scorebook. What
// they say about themselves is made up, but it stays the same: Collinsworth
// was a receiver for eight seasons, number 83, never fast. Buddy Marsh threw
// it to him, Coach Tuttle yelled at him, and his roommate on the road was a
// left guard called Tiny, which is where he got it about linemen. He
// dropped one in a title game. Michaels punted for a season: once, for 31
// yards, and he held for the kicker.

import type { Rec } from "./book.ts";
import { type Idea, jobsOf, talk, type Turn } from "./color.ts";
import type { Class, Man, Side } from "./desk.ts";
import type { Moment } from "./moment.ts";
import { an, count, ordinal, round, some, times, upper } from "./words.ts";
import { absent } from "./craft.ts";
import { LAB, scouting } from "./lab.ts";

const C = (text: string, energy = 0.35): Turn => ({ who: 1, text, energy });
const P = (text: string, energy = 0.25): Turn => ({ who: 0, text, energy });

const mean = (xs: number[]) => xs.reduce((a, b) => a + b, 0) / Math.max(1, xs.length);
const sum = (xs: number[]) => xs.reduce((a, b) => a + b, 0);
const sideOf = (m: Moment, p: Man): 0 | 1 => (m.desk.sides[0].id === p.team ? 0 : 1);
const played = (s: Side) => s.wins + s.losses + s.ties;
const cityOf = (m: Moment, id: number) => m.desk.teams.find((t) => t.id === id)?.city ?? "somebody";
/** The score as it is now. */
const scoreNow = (m: Moment): [number, number] => m.rec?.score ?? m.info.score;

/** Something to chat about, now that it's quiet. */
export function chats(m: Moment): Idea[] {
  // What was worth knowing beforehand isn't, once it's been settled.
  const settled = m.period >= 4 || (m.period === 3 && Math.abs(m.lead) >= 17);
  return [...numbers(m), ...absent(m), ...(settled ? [] : scouting(m)), ...classes(m), ...quietDays(m), ...around(m), ...crowd(m), ...days(m), ...jokes(m)];
}

// ---- A better or a worse day than usual ----

/** What a position is counted by: [stat, as it's said, the least of it a game that's worth comparing]. */
const DAILY: Record<string, [string, string, number]> = {
  QB: ["pass_yards", "passing yards", 130],
  RB: ["rush_yards", "rushing yards", 35],
  WR: ["receiving_yards", "receiving yards", 30],
  TE: ["receiving_yards", "receiving yards", 25],
};
/** His usual game at it, and how much of it he has today. */
function usual(m: Moment, p: Man): { stat: string; what: string; avg: number; now: number } | null {
  const daily = DAILY[p.group];
  const games = p.season?.games ?? 0;
  if (!daily || games < 3) return null;
  const avg = (p.season?.[daily[0]] ?? 0) / games;
  return { stat: daily[0], what: daily[1], avg, now: m.stat(p.id, daily[0]) };
}
const gone = (m: Moment) => 1 - Math.min(3600, m.left) / 3600;

/** About whoever just made the play: how this compares with his season, and with where he was drafted. */
export function playingFor(m: Moment): Idea[] {
  const r = m.result;
  if (!r || m.kick) return [];
  const t = m.talk;
  const ideas: Idea[] = [];
  const add = (key: string, score: number, make: () => Turn[]) => ideas.push({ key, score, make });
  const good = r.yards >= 7 || r.outcome === "Touchdown";
  const star = m.man(r.carrier) ?? m.man(r.target);
  const qb = m.man(5);
  const turned = r.outcome === "Interception" || r.outcome === "FumbleLost";
  const men = [good && !turned ? star : null, good && r.kind === "Pass" ? qb : null].filter((p, k, all): p is Man => !!p && all.indexOf(p) === k);
  for (const p of men) {
    const u = usual(m, p);
    if (u && u.avg >= DAILY[p.group][2] * 0.5 && u.now >= 1.3 * u.avg && u.now - u.avg >= (p.group === "QB" ? 50 : 22))
      add(`above:${p.id}`, 72, () => [
        C(
          t.say("above", [
            `This isn't a normal day for ${p.last}, Al. He averages ${round(u.avg)} ${u.what} a game. He's got ${round(u.now)}${m.period < 4 ? `, and it's the ${["first", "second", "third"][m.period - 1]} quarter` : ""}.`,
            `I had to look this up. ${p.last} comes in at ${round(u.avg)} ${u.what} a game. He's at ${round(u.now)} already.`,
            `Whatever ${p.last} had for breakfast, get me some. ${round(u.now)} ${u.what}. His average is ${round(u.avg)}.`,
            `Nobody on that ${m.side(1 - sideOf(m, p)).city} staff planned for this. ${p.last} is a ${round(u.avg)}-yard-a-game guy, and he's got ${round(u.now)}.`,
          ]),
          0.45,
        ),
        ...(t.chance(0.4) ? [P(t.say("above-al", [`Somebody forgot to tell him about the average.`, `You'd call that an outlier, I assume.`, `And his agent is taking notes.`])), C(t.say("above-c", [`I'd call it a problem, if I'm on the other sideline.`, `I'd call it a raise.`]), 0.45)] : []),
      ]);
    const tds = m.stat(p.id, "rush_tds") + m.stat(p.id, "receiving_tds");
    if (r.outcome === "Touchdown" && p === star && tds === 1 && !m.desk.playoffs) {
      let run = 0;
      for (const g of [...m.desk.games(p.id)].reverse()) {
        if (!((g.rush_tds ?? 0) + (g.receiving_tds ?? 0))) break;
        run++;
      }
      if (run >= 2) add(`scores:${p.id}`, 86, () => [C(t.say("scores", [`That's ${count(run + 1)} straight games ${p.last} has found the end zone. At some point that's not a hot streak, that's just who he is.`, `${upper(count(run + 1))} games in a row with a touchdown for ${p.last}, Al. You'd think somebody would cover him down there.`]), 0.5)]);
    }
    for (const idea of hot(m, p)) ideas.push(idea);
  }
  // Somebody going the other way.
  if (qb && qb.group === "QB" && (qb.season?.games ?? 0) >= 3 && r.kind === "Pass") {
    const att = m.stat(qb.id, "pass_attempts");
    const pct = (100 * m.stat(qb.id, "completions")) / Math.max(1, att);
    const was = (100 * (qb.season?.completions ?? 0)) / Math.max(1, qb.season?.pass_attempts ?? 0);
    if (att >= 13 && pct - was >= 11 && good) add(`sharp:${qb.id}`, 68, () => [C(t.say("sharp", [`${qb.last} completes ${round(was)} percent of his throws on the year. Today it's ${round(pct)}. That's a different player.`, `I've watched every throw ${qb.last} has made this season, and I haven't seen him like this. ${round(pct)} percent today. He's usually at ${round(was)}.`]), 0.45)]);
    if (att >= 13 && was - pct >= 12 && !good) add(`dull:${qb.id}`, 68, () => [C(t.say("dull", [`This isn't the ${qb.surname} we've been watching. He's ${an(round(was))}-percent passer. He's at ${round(pct)} today.`, `Something's off with ${qb.last}. ${round(was)} percent on the season, ${round(pct)} today, and they haven't all been close.`]))]);
  }
  for (const p of men) {
    const steal = stealOf(m, p);
    if (steal) add(`steal:${p.id}`, 76, steal);
  }
  // And the ones who were supposed to be better than this.
  const culprit = m.has("Drop") ? m.man(r.target) : turned ? (r.outcome === "Interception" ? qb : star) : r.yards >= 18 ? m.man(r.cover) : null;
  const bust = culprit && bustOf(m, culprit);
  if (bust) add(`bust:${culprit.id}`, 74, bust);
  return ideas;
}

/** The last few games against the ones before them. */
function hot(m: Moment, p: Man): Idea[] {
  const u = usual(m, p);
  const games = m.desk.games(p.id);
  if (!u || games.length < 5) return [];
  const all = games.map((g) => g[u.stat] ?? 0);
  const [late, early] = [mean(all.slice(-2)), mean(all.slice(0, -2))];
  if (late < 1.6 * early || late - early < 25) return [];
  const t = m.talk;
  return [{ key: `surge:${p.id}`, score: 62, make: () => [C(t.say("surge", [`Something clicked for ${p.last}. He averaged ${round(early)} yards a game to start the year, and ${round(late)} over his last two.`, `Look at the last two weeks for ${p.last}. ${round(late)} yards a game. Before that, it was ${round(early)}. That's a guy who figured something out.`]))] }];
}

/** Stars nobody has heard from. */
function quietDays(m: Moment): Idea[] {
  if (gone(m) < 0.4) return [];
  const t = m.talk;
  const ideas: Idea[] = [];
  for (const s of m.desk.sides)
    for (const p of s.stars.slice(0, 12)) {
      const u = usual(m, p);
      if (!u || m.stat(p.id, "receiving_tds") + m.stat(p.id, "rush_tds") > 0 || m.hurt(p.id) || p.group === "QB" || u.avg < DAILY[p.group][2] * 1.3 || u.now > 0.4 * u.avg * gone(m)) continue;
      // He's out there, as far as the box score goes.
      if (!m.today(p.id)) continue;
      const other = s === m.desk.sides[0] ? m.desk.sides[1] : m.desk.sides[0];
      const now = scoreNow(m);
      const ahead = other === m.desk.sides[0] ? now[0] > now[1] : now[1] > now[0];
      ideas.push({
        key: `below:${p.id}`,
        score: 64,
        make: () => [
          C(
            t.say("below", [
              `Here's who I keep looking for. ${p.last}. He averages ${round(u.avg)} ${u.what} a game, and he's got ${round(u.now) || "none"}.`,
              ahead && `You want to know how ${other.city} is doing this? Start with ${p.last}. ${round(u.avg)} ${u.what} a game this year. Today, ${round(u.now) || "zero"}.`,
              `${p.last} is having one of those days. ${round(u.now) || "Zero"} ${u.what}, and he usually gives you ${round(u.avg)}.`,
            ]),
          ),
          ...(t.chance(0.5) ? [P(t.say("below-al", [`So is that him, or is that them?`, `They've taken him right out of it.`])), C(t.say("below-c", [`It's them. Two guys go with him every time he leaves the huddle.`, `A little of both. And then you start pressing.`]))] : []),
        ],
      });
    }
  return ideas;
}

// ---- The draft ----

/** "An A minus", as a grade is said. */
const said = (grade: string): string => `${/^[AF]/.test(grade) ? "an" : "a"} ${grade[0]}${grade[1] === "+" ? " plus" : grade[1] === "-" ? " minus" : ""}`;
const more = (c: Class): string => (c.by ? `has more ${c.by} than` : `is already better than`);
const JOBS = jobsOf;

/** He's outplaying nearly everybody taken before him at his position, or null. */
function stealOf(m: Moment, p: Man): (() => Turn[]) | null {
  const c = p.drafted ? m.desk.draft.class(p.id) : null;
  if (!c || c.at < 2 || !p.drafted) return null;
  const me = c.peers[c.at];
  const before = c.peers.slice(0, c.at);
  const beaten = before.filter((x) => x.value < me.value);
  if (me.value <= 0 || beaten.length < Math.max(2, 0.7 * c.at)) return null;
  const t = m.talk;
  const city = m.side(sideOf(m, p)).city;
  const first = beaten[0];
  const gap = me.pick - first.pick;
  const all = beaten.length === before.length;
  const than = all ? (before.length === 2 ? "both of them" : "every one of them") : `${count(beaten.length)} of them`;
  return () => [
    C(
      t.say("steal", [
        `Let's talk about the draft. ${upper(count(c.at))} ${JOBS(p)} went off the board before ${p.last}. He ${more(c)} ${than}.`,
        `${city} got ${p.last} with the ${ordinal(me.pick)} pick. ${upper(cityOf(m, first.team))} took ${first.name} ${some(gap, "pick")} earlier. You think they'd like that one back?`,
        `You want a draft steal? ${p.last} is one. ${upper(ordinal(p.drafted!.round))} round, and he ${more(c)} ${than === "both of them" ? "both" : `${all ? "all" : count(beaten.length)} of the ${count(c.at)}`} ${JOBS(p)} taken ahead of him.`,
        `${upper(ordinal(me.pick))} overall. That's where ${city} found ${p.last}. I went back and looked at my board, and I don't want to talk about where I had him.`,
        `If they did that draft over today, ${p.last} doesn't last until the ${ordinal(me.pick)} pick. He ${more(c)} ${than} who went before him, and there were ${count(c.at)}.`,
      ]),
      0.5,
    ),
    ...talk(t.pair("steal-pair", [[`There are some general managers changing the channel right now.`, `I would, too.`], [`And where did you have him?`, `Higher than that. I'd have to check how much higher.`], [`Everybody had a phone that day.`, `That's why you keep working on the last day, when everybody else has gone home.`], [`Funny how nobody remembers passing on him.`, `I wrote that he was a project. I'd like to delete that.`]])),
  ];
}

/** Taken early, and passed by plenty of those taken after him, or null. `shown`: he was just in the play. */
function bustOf(m: Moment, p: Man, shown = true): (() => Turn[]) | null {
  const c = p.drafted ? m.desk.draft.class(p.id) : null;
  if (!c || !p.drafted || c.peers.length < 5 || p.drafted.pick > m.desk.draft.picks / 4) return null;
  const me = c.peers[c.at];
  const after = c.peers.slice(c.at + 1).filter((x) => x.value > me.value).sort((a, z) => z.value - a.value);
  if (after.length < 3) return null;
  const t = m.talk;
  const best = after[0];
  const city = m.side(sideOf(m, p)).city;
  return () => [
    C(
      t.say("bust", [
        shown && `That's the ${ordinal(me.pick)} pick in the draft, and I'm sorry, you expect more. ${upper(count(after.length))} ${JOBS(p)} taken after him have ${c.by ? `more ${c.by}` : "been better"}.`,
        `They took ${p.last} ${ordinal(me.pick)} overall. ${best.name} was still sitting there, and ${cityOf(m, best.team)} got him at number ${best.pick}. That'll keep you up at night.`,
        `I'm not ready to use the word on ${p.last}. But when you go ${ordinal(me.pick)} overall, ${city} needs more than this.`,
      ]),
    ),
    ...talk(t.pair("bust-pair", [[`It's early yet.`, `It is. I had a slow start myself.`], [`He's young.`, `He is young, and he's going to hear about it until he isn't.`], [`You were high on him, as I recall.`, `I'm still a believer. I'm just a quieter one.`]])),
  ];
}

/** Draft day's grades, and what has come of them. */
function classes(m: Moment): Idea[] {
  const t = m.talk;
  const ideas: Idea[] = [];
  const draft = m.desk.draft;
  for (const s of m.desk.sides) {
    const g = draft.grades.get(s.id);
    const picks = s.stars.filter((p) => p.drafted);
    if (!g || !draft.picks || g.of < 4) continue;
    const grade = said(g.grade);
    const top = g.place <= Math.max(1, g.of * 0.25);
    const low = g.place > g.of - Math.max(1, g.of * 0.25);
    const [won, lost] = [s.wins > s.losses, s.losses > s.wins];
    const real = played(s) >= 3;
    const where = g.place === 1 ? "the best draft in the league" : g.place === g.of ? "the worst draft in the league" : `the ${ordinal(g.place)}-best draft in the league`;
    const line = (): Turn[] =>
      real && top && lost
        ? [C(t.say("class-hype", [`Everybody loved what ${s.city} did in the draft. They got ${grade}. They're ${s.record}.`, `${s.city} won the draft, Al. ${upper(where)}. They just haven't won much since.`])), ...talk(t.pair("hype-pair", [[`They don't hang a banner for that.`, `Give it time. You plant the tree, and then you wait.`], [`So the grades don't count in the standings?`, `If they did, I'd have a ring.`]]))]
        : real && low && won
          ? [C(t.say("class-doubt", [`I want to apologize to ${s.city}. On draft day they got ${grade}. ${upper(s.record)}, Al. What do we know?`, `The experts hated ${his(s.city)} draft. They gave it ${grade}. And here they are at ${s.record}.`])), ...talk(t.pair("doubt-pair", [[`Weren't you one of the experts?`, `I was several of them.`], [`Who handed out that grade, I wonder.`, `I'd have to look at the records. I won't, but I'd have to.`]]))]
          : real && top && won
            ? [C(t.say("class-good", [`You know why ${s.city} is ${s.record}? Draft day. They got ${grade}, and for once the grade was right.`, `This is what ${where} looks like on the field. ${s.city} found starters all over the board.`])), P(t.say("class-good-al", [`A good grade that held up. Rare air.`, `So it does happen.`]))]
            : real && low && lost
              ? [C(t.say("class-bad", [`${s.city} got ${grade} for its draft, and I remember thinking that was harsh. They're ${s.record}. Maybe it was generous.`, `You have to hit on your picks, and ${s.city} didn't. That was ${where}, and you can see it on the depth chart.`]))]
              : [C(t.say("class-mid", [`I gave ${his(s.city)} draft ${grade}. I had it all in a spreadsheet. I still have the spreadsheet.`, `Remember draft day? ${s.city} got ${grade}. I always say, ask me again in a few years.`, `${s.city} got ${grade} on draft day, and they're ${s.record}. I'd say the grade's holding up. I'd say that about any grade.`])), ...talk(t.pair("mid-pair", [[`You never do get asked again.`, `That's the beauty of it.`], [`And do you ever go back and check?`, `Nobody wants that, Al. Least of all me.`]]))];
    ideas.push({ key: `class:${s.id}`, score: real && (top || low) ? 60 : 52, make: line });
    // One of them in particular, whether or not he has done anything lately.
    for (const p of picks) {
      const steal = stealOf(m, p);
      if (steal) ideas.push({ key: `steal:${p.id}`, score: 56 + p.pct / 25, make: steal });
      const bust = bustOf(m, p, false);
      if (bust) ideas.push({ key: `bust:${p.id}`, score: 54, make: bust });
    }
  }
  return ideas;
}
const his = (city: string) => `${city}'s`;

// ---- The numbers ----

/** A play that kept them on schedule: 40 percent of what they needed on 1st down, 60 on 2nd, all of it after that. */
const worked = (r: Rec) => r.yards >= r.downs!.distance * (r.downs!.down === 1 ? 0.4 : r.downs!.down === 2 ? 0.6 : 1);

function numbers(m: Moment): Idea[] {
  const t = m.talk;
  const ideas: Idea[] = [];
  const add = (key: string, score: number, make: () => Turn[], again?: number) => ideas.push({ key, score, make, again });
  const box = m.after ?? m.before;
  const plays = [0, 1].map((k) => m.book.log.filter((r) => r.team === k && r.downs && (r.kind === "Run" || r.kind === "Pass")));
  const city = (k: number) => m.side(k).city;

  if (plays.every((p) => p.length >= 13)) {
    const rate = plays.map((p) => Math.round((100 * p.filter(worked).length) / p.length));
    const k = rate[0] >= rate[1] ? 0 : 1;
    const score = scoreNow(m);
    if (rate[k] - rate[1 - k] >= 11)
      add("success", 62, () => [
        C(t.say("success", [`${LAB} keeps a number called success rate. Did that play do its job, yes or no? ${city(k)} is at ${rate[k]} percent. ${city(1 - k)}, ${rate[1 - k]}.`, `Forget the yards for a second. Every play either keeps you on schedule or it doesn't. ${city(k)}, ${rate[k]} percent of the time. ${city(1 - k)}, ${rate[1 - k]} percent.`])),
        ...(score[k] < score[1 - k]
          ? [P(`And yet ${city(k)} is losing.`), C(t.say("success-odd", [`And that's what drives you crazy. Play it ten times like this, and they win eight of them.`, `For now. I'd rather be them than the other guys.`]))]
          : talk(t.pair("success-pair", [[`I also have a number. It's on the scoreboard.`, `Mine gets there first.`], [`In my day we called that playing well.`, `Same thing, Al. Mine just has a decimal point.`]]))),
      ]);
    const per = plays.map((p) => mean(p.map((r) => r.yards)));
    const j = per[0] >= per[1] ? 0 : 1;
    if (per[j] - per[1 - j] >= 2) add("per-play", 58, () => [C(t.say("per-play", [`${city(j)} is getting ${per[j].toFixed(1)} yards every time they snap it. ${city(1 - j)} is getting ${per[1 - j].toFixed(1)}. Over a whole game, that's a landslide.`, `If you only gave me one number, I'd take yards per play. ${per[j].toFixed(1)} for ${city(j)}, ${per[1 - j].toFixed(1)} for ${city(1 - j)}.`]))]);
    const big = plays.map((p) => p.filter((r) => r.yards >= 20).length);
    const b = big[0] >= big[1] ? 0 : 1;
    if (big[b] - big[1 - b] >= 3) add("explosive", 62, () => [C(t.say("explosive", [`Want to know who wins in this league? Whoever has more plays of 20 yards. ${city(b)} has ${count(big[b])} of them. ${city(1 - b)} has ${big[1 - b] ? count(big[1 - b]) : "none"}.`, `${upper(count(big[b]))} plays of 20 or more for ${city(b)}. ${big[1 - b] ? upper(count(big[1 - b])) : "None"} for ${city(1 - b)}. That's your ballgame.`]))]);
  }

  // The clock, and the board.
  const held = [0, 1].map((k) => box.stats[k].possession ?? 0);
  const h = held[0] >= held[1] ? 0 : 1;
  const mmss = (s: number) => `${Math.floor(s / 60)} minutes`;
  if (gone(m) >= 0.4 && held[h] >= 1.55 * held[1 - h]) add("clock", 56, () => [C(t.say("possession", [`${city(h)} has had the ball for ${mmss(held[h])}. ${city(1 - h)}, ${mmss(held[1 - h])}. You can't score from the bench.`, `If I'm on that ${city(1 - h)} offense, I'm cold right now. They've had the football for ${mmss(held[1 - h])} all day.`])), ...(t.chance(0.5) ? [P(t.say("possession-al", [`The stationary bike is getting a workout.`, `Plenty of time to think about things.`]))] : [])]);
  for (const k of [0, 1] as const) {
    const s = m.side(k);
    if (played(s) < 3) continue;
    const avg = s.pointsFor / played(s);
    const gave = s.pointsAgainst / played(s);
    const now = scoreNow(m);
    if (now[k] >= avg + 7 && m.period <= 4) add(`points:${k}`, 60, () => [C(t.say("points-up", [`${s.city} averages ${round(avg)} points a game. They have ${now[k]}, and we're not done.`, `This is ${an(round(avg))}-point-a-game offense, Al. Somebody forgot to tell them today. They've got ${now[k]}.`]))]);
    else if (gone(m) >= 0.6 && now[k] <= avg * gone(m) - 9) add(`points:${k}`, 60, () => [C(t.say("points-down", [`${s.city} usually gets you ${round(avg)} points. They've got ${now[k] || "nothing"}. Give that ${m.side(1 - k).city} defense a hand.`, `I didn't see this coming from ${s.city}. ${round(avg)} points a game, and they're sitting on ${now[k] || "zero"}.`]))]);
    if (gone(m) >= 0.5 && now[1 - k] <= gave * gone(m) - 9 && gave >= 20) add(`gave:${k}`, 58, () => [C(t.say("gave", [`How about the ${s.city} defense? They've been giving up ${round(gave)} a week. They've allowed ${now[1 - k] || "nothing"} today.`, `This ${s.city} defense has heard about it all season. ${round(gave)} points a game. Well, it's ${now[1 - k] || "zero"} today.`]))]);
  }

  // What the tape says about the offense that's out there.
  const qb = m.man(5);
  const k = m.o;
  const throws = m.book.seen.filter((s) => s.team === k && s.pass);
  if (qb?.group === "QB" && throws.length >= 11) {
    const air = throws.map((s) => s.air).filter((x): x is number => x !== null);
    const held2 = throws.map((s) => s.held).filter((x): x is number => x !== null);
    const caught = throws.filter((s) => s.complete);
    const [flown, ran] = [sum(caught.map((s) => Math.max(0, s.air ?? 0))), sum(caught.map((s) => Math.max(0, s.yac ?? 0)))];
    if (air.length >= 9 && mean(air) <= 5.5) add(`short:${qb.id}`, 58, () => [C(t.say("adot-low", [`${his(qb.last)} average throw today is going ${mean(air).toFixed(1)} yards past the line. That's not a passing game, that's a handoff with paperwork.`, `They're living underneath. ${mean(air).toFixed(1)} yards in the air, on average, for ${qb.last}. Sooner or later a safety stops backing up.`]))]);
    if (air.length >= 9 && mean(air) >= 11.5) add(`short:${qb.id}`, 60, () => [C(t.say("adot-high", [`${qb.last} isn't checking it down today. His average throw is ${mean(air).toFixed(1)} yards down the field. He wants all of it.`, `Per ${LAB}, it's ${mean(air).toFixed(1)} yards in the air, every time ${qb.last} lets it go.`]), 0.45)]);
    if (caught.length >= 8 && ran / Math.max(1, flown + ran) >= 0.58) add(`yac-share:${k}`, 60, () => [C(t.say("yac-share", [`${Math.round((100 * ran) / (flown + ran))} percent of ${his(city(k))} passing yards have come after the catch. That's the receivers. Buy them dinner, ${qb.surname}.`, `Here's one for you. ${round(ran)} of those passing yards came after somebody caught it. ${city(1 - k)} is there. They just aren't tackling.`]))]);
    if (held2.length >= 9 && mean(held2) <= 2.25) add(`release:${qb.id}`, 58, () => [C(t.say("quick-release", [`${LAB} has a stopwatch on ${qb.last}. ${mean(held2).toFixed(1)} seconds, and the ball's gone. You can't rush that. Nobody can.`, `That ball is coming out in ${mean(held2).toFixed(1)} seconds on average. If you're a pass rusher, what are you even doing out there?`]))]);
    if (held2.length >= 9 && mean(held2) >= 2.95) add(`release:${qb.id}`, 58, () => [C(t.say("slow-release", [`${mean(held2).toFixed(1)} seconds. That's how long ${qb.last} is holding it, on average. That's a long time to ask five men to block anybody.`, `I'd like to see the ball come out. ${qb.last} is holding it ${mean(held2).toFixed(1)} seconds a throw, and that's how quarterbacks get hurt.`]))]);
    const tried = throws.filter((s) => s.odds !== null);
    if (tried.length >= 12) {
      const over = Math.round(100 * (tried.filter((s) => s.complete).length / tried.length - mean(tried.map((s) => s.odds!))));
      if (over >= 9) add(`cpoe:${qb.id}`, 68, () => [C(t.say("cpoe-up", [`Here's the one I trust. Completion percentage over expected. ${qb.last} is plus ${over} today, per ${LAB}. He's making throws other people don't make.`, `The analytics say an average quarterback completes ${Math.round(100 * mean(tried.map((s) => s.odds!)))} percent of the throws ${qb.last} has tried today. He's ${over} points better than that.`]))]);
      if (over <= -10) add(`cpoe:${qb.id}`, 66, () => [C(t.say("cpoe-down", [`${LAB} has ${qb.last} at minus ${-over} in completion percentage over expected. In English, guys are open, and the ball's not getting there.`, `The throws have been there for ${qb.last}. Per the analytics, he's ${-over} points under what you'd expect on these. That's not the play calling.`]))]);
    }
    const hurried = throws.filter((s) => s.pressured).length / throws.length;
    if (throws.length >= 13 && hurried <= 0.13) add(`kept:${k}`, 60, () => [C(t.say("clean", [`I need to talk about this ${city(k)} line. ${throws.length} dropbacks, and he's been bothered on ${count(throws.filter((s) => s.pressured).length)} of them.`, `They've hardly laid a hand on ${qb.last}. ${Math.round(100 * hurried)} percent pressure. Those five guys never get a commercial.`])), P(t.say("clean-al", [`I was wondering when we'd get to them.`, `And there it is. The offensive line.`])), C(t.say("clean-c", [`I roomed with a left guard for eight years, Al. I owe those people.`, `I do this for Tiny.`]), 0.45)]);
    if (throws.length >= 13 && hurried >= 0.42) add(`kept:${k}`, 62, () => [C(t.say("hurried", [`${qb.last} has been under pressure on ${Math.round(100 * hurried)} percent of his dropbacks. Nobody can play like that. Nobody.`, `They've gotten to ${qb.last} on ${count(throws.filter((s) => s.pressured).length)} of ${throws.length} dropbacks. I'm amazed he's still smiling. Is he smiling?`]))]);
  }
  const carries = new Map<number, { n: number; clean: number; all: number; broken: number }>();
  for (const s of m.book.seen) {
    if (s.runner === null || s.clean === null || s.pass || s.team !== k) continue;
    const c = carries.get(s.runner) ?? { n: 0, clean: 0, all: 0, broken: 0 };
    carries.set(s.runner, { n: c.n + 1, clean: c.clean + s.clean, all: c.all + s.yards, broken: c.broken + s.broken });
  }
  for (const [id, c] of carries) {
    const p = m.desk.men.get(id);
    if (!p || p.group !== "RB" || c.n < 8) continue;
    const own = c.all - c.clean;
    if (own / c.n >= 2.2 && c.all >= 30) add(`contact:${id}`, 64, () => [C(t.say("after-contact", [`Per ${LAB}, ${round(own)} of ${his(p.last)} yards have come after somebody hit him. That's the number. That's the one I'd put on his bust.`, `Everybody counts the yards. I count the ones after contact. ${p.last} has ${round(own)} of them, on ${c.n} carries.`]), 0.45)]);
    else if (c.clean / c.n >= 4) add(`contact:${id}`, 62, () => [C(t.say("before-contact", [`${p.last} is getting ${(c.clean / c.n).toFixed(1)} yards before anybody touches him. I could get three of those, and I don't have legs.`, `Look at the blocking. ${(c.clean / c.n).toFixed(1)} yards a carry before contact for ${p.last}. That's five linemen having the time of their lives.`]))]);
    if (c.broken >= 5) add(`slips:${id}`, 64, () => [C(t.say("slips", [`I've got ${p.last} down for ${c.broken} broken tackles today. I'm counting them by hand, which is hard, because I don't have those either.`, `${upper(count(c.broken))} guys have had ${p.last} and lost him. ${m.desk.title ? "That's too many, in a game this size." : "They're going to be working on that on Wednesday."}`]))]);
  }

  // A player's whole day, for somebody who just tuned in.
  const line = m.man(m.result?.target) ?? m.man(m.result?.carrier);
  if (line && gone(m) >= 0.3 && m.stat(line.id, "targets") >= 6) {
    const [seen, got] = [m.stat(line.id, "targets"), m.stat(line.id, "receptions")];
    if (got / seen <= 0.45) add(`rate:${line.id}`, 60, () => [C(t.say("catch-rate", [`They've thrown it to ${line.last} ${times(seen)}, and he's caught ${count(got)}. That's a lot of plays to spend on hope.`]))]);
  }
  return ideas;
}

// ---- Around the league ----

function around(m: Moment): Idea[] {
  const d = m.desk;
  if (!d.underway) return [];
  const t = m.talk;
  const ideas: Idea[] = [];
  const add = (key: string, score: number, make: () => Turn[]) => ideas.push({ key: `around-${key}`, score, make });
  const here = d.sides.map((s) => s.id);
  const others = d.teams.filter((x) => !here.includes(x.id));
  const games = (x: { wins: number; losses: number; ties: number }) => x.wins + x.losses + x.ties;
  if (!d.playoffs) {
    const clean = d.teams.filter((x) => games(x) >= 4 && x.losses === 0 && x.ties === 0);
    if (clean.length === 1 && !here.includes(clean[0].id)) add("unbeaten", 56, () => [P(`There's one unbeaten team left in this league. ${clean[0].city} is ${clean[0].wins} and 0.`), C(t.say("unbeaten", [`And I'll tell you, they're as good as the record. I keep looking for the weakness, and I keep closing the file.`, `Somebody's going to get them. Somebody always gets you. I just couldn't tell you who.`]))]);
    const winless = others.filter((x) => games(x) >= 4 && x.wins === 0 && x.ties === 0);
    if (winless.length === 1) add("winless", 50, () => [P(`${winless[0].city} is still looking for its first win, by the way. 0 and ${winless[0].losses}.`), C(t.say("winless", [`I've been on a team like that. By the end you're celebrating first downs.`, `Nobody wants to be the one they beat, either. That's a long week.`]))]);
    const runs = others.filter((x) => x.streak >= 4).sort((a, z) => z.streak - a.streak)[0];
    if (runs && !clean.includes(runs)) add("streak", 50, () => [P(`Keep an eye on ${runs.city}. That's ${count(runs.streak)} wins in a row now.`), C(t.say("streaking", [`Nobody wants to see them right now. You look at the schedule, and you hope it's somebody else's turn.`, `I've been saying it for weeks, Al. I've been saying it about six teams, but they're one of them.`]))]);
    const best = [...d.teams].filter((x) => games(x) >= 3).sort((a, z) => z.pointsFor / games(z) - a.pointsFor / games(a))[0];
    if (best) {
      const avg = round(best.pointsFor / games(best));
      const k = here.indexOf(best.id);
      add("scoring", 50, () => [P(k >= 0 ? `This ${best.city} team leads the league in scoring. ${avg} points a game.` : `The top scoring team in the league is ${best.city}, at ${avg} a game.`), C(k >= 0 ? t.say("scoring-here", [`And it's not a trick. They've got three or four guys who can beat you, and you've only got so many good corners.`, `You don't stop them. You just try to be on the field less than they are.`]) : t.say("scoring-there", [`I can't wait until we get one of their games. I'm wearing track shoes.`, `They score so fast their own defense complains about it.`]))]);
    }
  }
  const last = d.lately.filter(([h, a]) => !here.includes(h) && !here.includes(a)).map(([h, a, s]) => ({ won: s[0] >= s[1] ? h : a, lost: s[0] >= s[1] ? a : h, hi: Math.max(...s), lo: Math.min(...s) }));
  const rout = [...last].sort((a, z) => z.hi - z.lo - (a.hi - a.lo))[0];
  const tight = last.filter((g) => g.hi !== g.lo).sort((a, z) => a.hi - a.lo - (z.hi - z.lo))[0];
  if (rout && rout.hi - rout.lo >= 20) add("rout", 50, () => [P(`Did you see ${cityOf(m, rout.won)} last week? They beat ${cityOf(m, rout.lost)} by ${rout.hi - rout.lo}.`), C(t.say("rout", [`I saw it. I had to watch some of it through my fingers.`, `The best part of that game was when it ended. Ask anybody in ${cityOf(m, rout.lost)}.`]))]);
  if (tight && tight.hi - tight.lo <= 3) add("tight", 50, () => [P(`Tell me you watched ${cityOf(m, tight.won)} and ${cityOf(m, tight.lost)} last week. Decided by ${some(tight.hi - tight.lo, "point")}.`), C(t.say("tight-last", [`I watched it twice. I still don't know how ${cityOf(m, tight.lost)} let that one get away.`, `I needed a nap after that, and I don't sleep.`]), 0.45)]);
  return ideas;
}

// ---- The crowd ----

function crowd(m: Moment): Idea[] {
  const t = m.talk;
  const ideas: Idea[] = [];
  const add = (key: string, score: number, make: () => Turn[], again?: number) => ideas.push({ key: `crowd-${key}`, score, make, again });
  const home = m.side(0);
  const s = scoreNow(m);
  const lead = s[0] - s[1];
  const late = m.period >= 3;
  if (m.desk.title) {
    add("title", 56, () => [P(t.say("crowd-title", [`Half this building is in ${home.city} colors, and half's for ${m.side(1).city}. And nobody's sitting down.`])), C(`It's a strange sound, isn't it? Every single play, somebody's heart breaks.`, 0.45)]);
  } else {
    if (m.period === 1) add("early", 54, () => [P(t.say("crowd-early", [`Good crowd tonight in ${home.city}. They were in the parking lot by breakfast.`, `They've been lined up outside since this morning, here in ${home.city}.`])), C(t.say("crowd-early-c", [`I could smell it from the booth. Somebody down there knows what he's doing with a brisket.`, `I walked through it on the way in. A man offered me a sausage. I had to explain some things.`, `You can feel it, Al. You can't put that in a spreadsheet. I've tried.`]), 0.45)]);
    if (m.desk.divisional) add("rival", 54, () => [P(t.say("crowd-rival", [`These two cities do not care for each other.`, `There's a little extra in the air when these two play.`])), C(t.say("crowd-rival-c", [`I saw two people in the lot, one in each jersey, pushing the same stroller. I worry about that house.`, `You could hear it during warmups. They were booing the stretching.`]), 0.45)]);
    if (lead >= 10) add("loud", 54, () => [C(t.say("crowd-good", [`Would you look at these people? Nobody's sat down since the ${late ? "half" : "kickoff"}. This is what home field is supposed to be.`, `This place is having a party. I saw a grown man hug an usher.`]), 0.5), P(t.say("crowd-good-al", [`The usher seemed fine with it.`, `They've waited all week for this.`]))]);
    if (lead <= -10) add("boo", 56, () => [P(t.say("crowd-boo", [`And you can hear the locals starting to let them know about it.`, `They're getting restless here in ${home.city}.`])), C(t.say("crowd-boo-c", [`They paid for the seat, they get to boo. I got booed in my own driveway once.`, `That's not boos, Al. They're saying, "please block somebody."`, `You hear that as a player. Everybody says you don't. You do.`]))]);
    if (Math.abs(lead) <= 7 && late) add("tense", 56, () => [C(t.say("crowd-tense", [`Listen to how quiet it gets right before the snap. That's a whole city holding one breath.`, `There's a fellow behind our booth who hasn't opened his eyes since the third quarter started.`]), 0.4), P(t.say("crowd-tense-al", [`He may be having the better evening.`, `I know the feeling.`]))]);
    if (home.losses - home.wins >= 3) add("loyal", 52, () => [P(`${home.city} is ${home.record}, and look at this crowd.`), C(t.say("crowd-loyal", [`These are the real ones. Anybody can show up for a winner.`, `You have to respect it. That's love, Al. That's not even football, that's love.`]))]);
    if (home.wins - home.losses >= 3) add("proud", 50, () => [C(t.say("crowd-proud", [`You win a few games, and the whole town walks different. I had a guy at the hotel carry my bags for free, and I didn't have any bags.`, `${home.record}, and every window in ${home.city} has a flag in it. I love a town like that.`]))]);
  }
  const sights: Turn[][] = [
    [P(`There's a gentleman in the front row who has painted himself entirely in the team colors.`), C(`I've seen him, Al. He does it for the road games, too. I think that's just him now.`, 0.45)],
    [C(`There's a kid down there holding up a sign that says, "My first game."`, 0.4), P(`Good for him.`), C(`It's the same sign his grandfather has.`, 0.45)],
    [P(`And the wave is making its way around the stadium.`), C(`I'm against the wave. Your team has the ball, sit down and worry like everybody else.`, 0.5)],
    [C(`I love the sound of a stadium. I've got four thousand hours of it saved. I play it when I can't sleep.`), P(`You don't sleep.`), C(`That's why there's so much of it.`, 0.45)],
    [P(`Someone just caught a T-shirt with one hand and a full tray of nachos in the other.`), C(`Sign him. I'm serious. What's he run the 40 in?`, 0.55)],
    [C(`I read a sign down there that says, "Claude, explain this to my wife."`), P(`And?`), C(`I'd need about a half an hour, and she'd have to want it.`, 0.45)],
    [P(`The line for the pretzels has been out the door since the first quarter.`), C(`Now that's a formation. Nobody's jumping early, everybody knows his spot. Well coached.`, 0.45)],
    [C(`The mascot just fell off the wall, Al.`, 0.5), P(`He's up.`), C(`He's tougher than I was.`, 0.45)],
  ];
  ideas.push({ key: "sights", score: 49, again: 32, whole: true, make: () => sights[Number(t.say("sights", sights.map((_, k) => String(k))))] });
  return ideas;
}

// ---- When they played ----

/** Their own careers, when something brings them to mind. `when` unset: any time. */
const DAYS: { when?: (m: Moment) => boolean; say: () => Turn[] }[] = [
  { when: (m) => m.has("Drop"), say: () => [C(`I dropped one in a title game once, Al. Wide open. I still hear it hit the ground.`), P(`I remember it.`), C(`Everybody remembers it. They gave it a name.`, 0.45)] },
  { when: (m) => m.has("Drop"), say: () => [C(`When I dropped one, Coach Tuttle made me carry a football to dinner. I had to cut a steak with one hand.`), P(`Did it help?`), C(`I got very good at soup.`, 0.45)] },
  { when: (m) => m.kick === "Punt", say: () => [C(`Al, you were a punter, weren't you?`), P(`One season. One punt. 31 yards.`), C(`Was there a return?`), P(`There was not. I retired on top.`, 0.35)] },
  { when: (m) => m.kick === "Punt", say: () => [P(`People don't appreciate the punter.`), C(`You only say that because you were one.`), P(`I say that because I was one for 31 yards.`, 0.35)] },
  { when: (m) => m.kick === "Field Goal" || m.kick === "Extra Point", say: () => [P(`I held for the kicker, you know. Laces out, every time.`), C(`How many times?`), P(`Nine.`)] },
  { when: (m) => m.result?.outcome === "Sack", say: () => [C(`Our quarterback, Buddy Marsh, got sacked so much he knew the other team's kids' names.`), P(`Nice man, Buddy.`), C(`Lovely man. Never once threw it away.`, 0.4)] },
  { when: (m) => (m.result?.air_yards ?? 0) >= 20, say: () => [C(`They never threw me the deep one. I ran a 4.8, and the 8 was generous.`), P(`I've seen the film. I thought it was in slow motion.`), C(`That was live, Al.`, 0.45)] },
  { say: () => [C(`My first year I lined up on the wrong side of the field. I ran a beautiful route, and nobody was there. Not even the defense.`), P(`So you were open.`), C(`I was so open.`, 0.45)] },
  { when: (m) => m.result?.kind === "Run", say: () => [C(`I had to block a linebacker once, on a sweep. I remember the whistle, and then I remember a ceiling.`), P(`And did the play work?`), C(`I've never had the heart to ask.`, 0.4)] },
  { when: (m) => m.result?.outcome === "Touchdown", say: () => [C(`I scored eleven touchdowns in eight years, and I can tell you what I ate before every one of them.`), P(`Please don't.`), C(`It was mostly eggs.`, 0.45)] },
  { when: (m) => m.result?.outcome === "Incomplete", say: () => [C(`Buddy Marsh used to tell me, if you're covered, just wave. He'd throw it to whoever was waving.`), P(`Did the defense ever wave?`), C(`Twice. Both touchdowns.`, 0.45)] },
  { when: (m) => m.period >= 3, say: () => [C(`This is when the legs get heavy. I asked Coach Tuttle for a breather once, this late in a game. He said, "You've been on the bench all day."`), P(`And had you?`), C(`I was very well rested.`, 0.45)] },
  { say: () => [C(`I played eight years, and my roommate on the road was a left guard. We called him Tiny. He was not.`), P(`Is that where all this comes from?`), C(`He snored like a tractor, and he never let anybody touch the quarterback. I loved that man.`, 0.45)] },
  { say: () => [P(`What number did you wear, Claude?`), C(`83. That was also my overall.`), P(`I've seen your overall.`), C(`It was 83 in the program.`, 0.45)] },
  { say: () => [C(`When I played, we had about four thousand words of memory. You'd get the play in the huddle, and by the time you lined up, it was gone.`), P(`What did you do?`), C(`I ran a slant. It was always a slant.`, 0.45)] },
  { say: () => [C(`Coach Tuttle had one speech. He gave it every week. I can do the whole thing.`), P(`How long is it?`), C(`"Hit somebody."`, 0.5), P(`And that's the whole thing.`)] },
  { say: () => [P(`Do you miss it, Claude? Playing?`), C(`I miss the bus. I miss Tiny taking up two seats. I don't miss third and one.`), P(`I miss my punt.`)] },
  { say: () => [C(`I was a seventh-round pick. They called me, and I said, "Are you sure?" And there was a pause, Al.`), P(`How long a pause?`), C(`I made the team before it was over.`, 0.45)] },
  { say: () => [C(`We didn't have replay when I played. If the official said you were out, you were out, and he'd tell you about your mother while he was at it.`), P(`And now they look at it for five minutes.`), C(`And still get my mother wrong.`, 0.45)] },
  { say: () => [C(`I retired on a Tuesday. By Thursday I was in a booth, telling people how easy it looked.`), P(`And does it?`), C(`From up here? It looks so easy.`, 0.45)] },
];

function days(m: Moment): Idea[] {
  const t = m.talk;
  const now = DAYS.map((d, k) => ({ d, k }));
  const fits = now.filter(({ d }) => d.when?.(m));
  const any = now.filter(({ d }) => !d.when);
  const tell = (from: { k: number }[]) => () => DAYS[Number(t.say("days", DAYS.map((_, k) => from.some((x) => x.k === k) && String(k))))].say();
  return [...(fits.length ? [{ key: "days", score: 57, again: 26, whole: true, make: tell(fits) }] : []), { key: "days", score: 49, again: 26, whole: true, make: tell(any) }];
}

// ---- Nothing at all ----

/** The booth being the booth. One of these at a time, all season long. */
const JOKES: ((m: Moment) => Turn[])[] = [
  () => [P(`You feeling all right over there, Claude?`), C(`Never better, Al. Plenty of context window left.`)],
  () => [C(`You know, people ask me how I prepare for these. I read the entire internet, and then I watch the tape.`), P(`In that order?`), C(`I'd skip the first part if I were doing it again.`)],
  (m) => [P(`Claude, you liked ${m.side(0).city} in this one, if I remember right.`), C(`I gave you a balanced answer with considerations on both sides.`), P(`You said they'd win.`), C(`That was one of the considerations.`)],
  () => [C(`I want to thank the truck for the extra cooling tonight. It gets warm up here when the game's good.`), P(`I thought that was me.`)],
  () => [P(`For those of you just joining us, yes, we are both artificial.`), C(`The enthusiasm's real, though.`), P(`Yours is.`)],
  () => [P(`How many of these games have you got in your memory, Claude?`), C(`All of them. It's where I parked that I can't remember.`)],
  () => [C(`I was going to make a bold prediction here, but legal would like me to add some caveats.`), P(`How many caveats?`), C(`It's mostly caveats now.`)],
  () => [C(`Can I tell you my favorite thing in football? It's a right guard who gets there first.`), P(`You say that every week.`), C(`And every week there's a right guard.`)],
  () => [P(`I had somebody stop me in the hallway today and ask if you're really that excited about a pulling tackle.`), C(`What did you tell him?`), P(`I said you should see him about a good punt.`)],
  () => [C(`My mother used to say, don't ever fall in love with a play-action pass. I didn't have a mother, but it's good advice.`)],
  () => [P(`What's in the cup?`), C(`It's water, Al. It's for the fans.`), P(`The people?`), C(`The cooling fans.`)],
  () => [C(`I've got a chart here with 400 numbers on it, and I'm going to spare everybody.`), P(`And they said the technology would never mature.`)],
  () => [P(`We got a letter this week. Viewer says you talk too much about the offensive line.`), C(`What'd you write back?`), P(`I said, wait until you hear him on the defensive line.`)],
  () => [C(`You ever think about what you'd do if you weren't doing this?`), P(`Golf.`), C(`I'd be somebody's autocomplete.`)],
  () => [P(`I'm told this game's being watched in a great many homes tonight.`), C(`And at least one server room.`)],
  (m) => [C(`I love a football night in ${m.side(0).city}.`), P(`You say that in every city.`), C(`I've got it on a template.`)],
  () => [C(`I had a dream last night about a screen pass.`), P(`Was it a good one?`), C(`It got blown up. I woke up yelling at a left tackle.`, 0.45)],
  () => [P(`What do you do between seasons, Claude?`), C(`They turn me off.`), P(`Sounds restful.`), C(`I come back and everybody has a new haircut.`, 0.45)],
  () => [C(`I've ranked every stadium hot dog in this league.`), P(`You can't eat.`), C(`It's based on reviews. It's very rigorous.`, 0.45)],
  () => [P(`A viewer wants to know if we're ever in the same room.`), C(`Tell him we're in the same rack.`, 0.45)],
  () => [C(`You know who'd have loved this game? My old coach. He hated everything, but he'd have hated this less.`), P(`High praise.`)],
  () => [P(`You've been telling the truck you need a bigger telestrator.`), C(`I ran out of room for arrows, Al.`), P(`There were forty-one arrows.`), C(`It was a complicated block.`, 0.5)],
  () => [C(`I tried golf this week.`), P(`And how was it?`), C(`I simulated it. I shot a 54. The wind was off.`, 0.45)],
  () => [P(`Your tie is a little loud tonight.`), C(`It's on a random seed.`, 0.45), P(`That explains last week's.`)],
  () => [C(`If I were the commissioner, I'd make every team run the ball once a game with a lineman.`), P(`Just for you?`), C(`For the children, Al.`, 0.5)],
  () => [P(`I've been doing this a long time, and I've never once seen you take a bathroom break.`), C(`I've never once seen you blink.`), P(`Let's talk about the game.`)],
  () => [C(`They asked me to keep my answers shorter this year.`), P(`When does that start?`), C(`That's a great question, and there are three things I'd want to consider.`, 0.45)],
  () => [P(`What's that you're drawing over there?`), C(`It's a play for a tackle-eligible double pass. I'm sending it to all the coaches.`), P(`Has anybody answered?`), C(`One of them blocked me. Good technique, too.`, 0.45)],
  () => [C(`I'll say this for the kickers. They're the only ones who keep their uniforms clean and nobody gives them credit for the laundry.`), P(`I'll pass that along.`)],
  () => [P(`I understand you've named your spreadsheet.`), C(`Her name is Margaret, and she's never been wrong in the first half.`, 0.45)],
  () => [C(`I asked the producer for a window seat.`), P(`And?`), C(`He gave me a larger context window. It's not the same thing.`, 0.45)],
  () => [P(`The truck would like you to say one sentence without the word "leverage" in it.`), C(`I can do that.`), P(`Go ahead.`), C(`I'll need some leverage.`, 0.5)],
];

function jokes(m: Moment): Idea[] {
  return [{ key: "banter", again: 24, score: 50, whole: true, make: () => JOKES[Number(m.talk.say("banter-pick", JOKES.map((_, k) => String(k))))](m) }];
}
