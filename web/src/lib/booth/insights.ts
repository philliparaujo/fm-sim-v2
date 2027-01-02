// What the tape shows: patterns in the plays so far that a viewer wouldn't
// have counted. The play-by-play log gives every play of the game (by
// concept, side, down and half); the scorebook's `seen` adds what only
// shows on the field (pressure, blitzes, man or zone), for the plays that
// were shown. Each is only worth saying when there's enough of it and the
// difference is big, so the bars here are high.

import { drives, type Rec } from "./book.ts";
import type { Idea, Turn } from "./color.ts";
import type { Moment } from "./moment.ts";
import { count, round, times, upper, yards } from "./words.ts";

const C = (text: string, energy = 0.35): Turn => ({ who: 1, text, energy });
const P = (text: string, energy = 0.25): Turn => ({ who: 0, text, energy });

/** Play concepts as they're talked about: [in the play's name, one, several]. */
const CONCEPTS: [RegExp, string, string][] = [
  [/Screen/, "screen", "screens"],
  [/^PA |Play Action|Boot/, "play-action pass", "play-action passes"],
  [/Draw/, "draw", "draws"],
  [/Counter/, "counter", "counters"],
  [/Sweep|Toss|Jet/, "sweep", "sweeps"],
  [/Zone Read|Power Read|QB /, "quarterback run", "quarterback runs"],
  [/Trap/, "trap", "traps"],
  [/Vertical|Shot|Seam|Post/, "deep shot", "deep shots"],
];

const mean = (xs: number[]) => xs.reduce((a, b) => a + b, 0) / Math.max(1, xs.length);
const gains = (rs: Rec[]) => mean(rs.map((r) => r.yards));

export function insights(m: Moment): Idea[] {
  const t = m.talk;
  const ideas: Idea[] = [];
  const add = (key: string, score: number, make: () => Turn[], again?: number) => ideas.push({ key, score, make, again });
  const rec = m.rec;
  /** The last idea says this of the quarterback's day. */
  const tag = (good: boolean) => {
    const q = m.man(5);
    if (q) ideas.at(-1)!.tone = { id: q.id, good };
  };
  if (!rec || m.kick || !rec.downs) return ideas;
  const o = m.o;
  const off = m.offense.city;
  const def = m.defense.city;
  const mine = m.book.log.filter((r) => r.team === o && r.downs && (r.kind === "Run" || r.kind === "Pass"));
  const runs = mine.filter((r) => r.kind === "Run");
  const passes = mine.filter((r) => r.kind === "Pass");
  const qb = m.man(5)?.last ?? "the quarterback";

  // ---- The same idea, over and over ----
  const concept = CONCEPTS.find(([re]) => re.test(rec.play));
  if (concept) {
    const same = mine.filter((r) => concept[0].test(r.play));
    const avg = gains(same);
    const n = same.length;
    if (n >= 3 && avg >= 7 && rec.yards >= 4)
      add(`concept:${o}:${concept[1]}`, 68, () => [
        C(
          t.say("concept-good", [
            `You know what that was? Another ${concept[1]}. That's ${count(n)} of them, and they're getting ${round(avg)} yards a pop. At some point ${def} has to stop being surprised.`,
            `They keep going back to the ${concept[1]}, Al. ${upper(count(n))} times now, ${round(avg)} yards a snap. I wouldn't stop either.`,
            `Here's what I'd be yelling about on the ${def} sideline. ${n} ${concept[2]}, ${round(n * avg)} yards. Same picture every time.`,
          ]),
        ),
      ], 40);
    if (n >= 4 && avg <= 1.5 && rec.yards <= 2)
      add(`concept-bad:${o}:${concept[1]}`, 64, () => [C(t.say("concept-bad", [`That's ${count(n)} ${concept[2]}, and they have ${Math.max(0, round(n * avg))} yards to show for it. ${def} knows it's coming. I know it's coming.`, `I think you can cross the ${concept[1]} off the sheet, Al. ${def} has an answer for it every single time.`])), ...(t.chance(0.5) ? [P(t.say("concept-al", [`You want to call down and tell them?`, `I'm sure they'd love to hear from you.`]))] : [])]);
  }
  // The very same call.
  const scrambled = (r: Rec) => /scramble/i.test(r.text);
  const twin = mine.find((r) => r.play === rec.play && r.kind === rec.kind && !scrambled(r) && r.index < rec.index - 3 && r.yards >= 15);
  if (twin && !m.result?.scramble && !scrambled(rec) && rec.yards >= 10) add(`twin:${rec.play}`, 84, () => [C(t.say("twin", [`That is the exact same play they hit for ${round(twin.yards)} earlier! Same look and everything.`, `Hold on, we've seen this one! They ran that earlier and got ${round(twin.yards)} out of it. They went back to the well, and there was still water in it.`]), 0.55)]);

  // ---- Left or right ----
  const left = runs.filter((r) => / Left$/.test(r.play));
  const right = runs.filter((r) => / Right$/.test(r.play));
  if (rec.kind === "Run" && left.length >= 4 && right.length >= 4) {
    const [l, r] = [gains(left), gains(right)];
    if (Math.abs(l - r) >= 2.4 && Math.max(l, r) >= 4.5) {
      const [good, bad, where, other] = l > r ? [l, r, "left", "right"] : [r, l, "right", "left"];
      add(`side:${o}`, 66, () => [C(t.say("side", [`Here's a little thing I've been tracking. Behind the ${where} side, they're getting ${good.toFixed(1)} a carry. To the ${other}? ${bad > 0 ? bad.toFixed(1) : "They're going backwards"}. If I'm ${def}, I know which way I'm leaning.`, `I've charted all of these runs. When ${off} goes ${where}, it's ${good.toFixed(1)} a pop. They go ${other}, there's nothing there.`, `If ${off} lines up to run it to the ${where}, get some help over there. ${good.toFixed(1)} a carry that way, and ${bad > 0 ? bad.toFixed(1) : "nothing"} the other way.`, `There's a good side of that ${off} line, and it's the ${where}. ${good.toFixed(1)} yards a carry. Go the other way, and ${bad > 0 ? `you get ${bad.toFixed(1)}` : "you're going backwards"}.`]))]);
    }
  }

  // ---- Before the half, and since ----
  if (m.period === 3 || m.period === 4) {
    const split = (rs: Rec[]) => [rs.filter((r) => r.period <= 2), rs.filter((r) => r.period >= 3)];
    const [r1, r2] = split(runs);
    // (Not if the back has just gone for a dozen, or the other side is the one pulling away.)
    if (r1.length >= 6 && r2.length >= 5 && Math.abs(gains(r1) - gains(r2)) >= 2 && (gains(r2) > gains(r1) ? rec.yards >= 3 : rec.kind === "Run" && rec.yards <= 3 && m.lead <= 10)) {
      const up = gains(r2) > gains(r1);
      add(`adjust-run:${o}`, 72, () => [
        up
          ? C(t.say("adjust-up", [`Somebody earned his money at halftime. ${off} ran for ${gains(r1).toFixed(1)} a carry in the first half. Since then? ${gains(r2).toFixed(1)}. That's not luck, that's a meeting.`, `This is a different running game than the one we saw before the half, Al. It was ${gains(r1).toFixed(1)} a carry. Now it's ${gains(r2).toFixed(1)}.`]))
          : C(t.say("adjust-down", [`Credit the ${def} staff. They were giving up ${gains(r1).toFixed(1)} a carry in the first half, and it's ${gains(r2).toFixed(1)} since. They found something in that locker room.`, `Whatever ${def} changed at halftime, it worked. That running game has just disappeared.`])),
      ]);
    }
    const [p1, p2] = split(passes);
    if (p1.length >= 9 && p2.length >= 7 && Math.abs(gains(p1) - gains(p2)) >= 2.8) {
      const up = gains(p2) > gains(p1);
      if (up ? rec.kind === "Pass" && rec.yards >= 5 : rec.yards < 8) {
        add(`adjust-pass:${o}`, 70, () => [C(up ? t.say("adjust-pup", [`${qb} came out of that locker room a different guy. He's averaging ${gains(p2).toFixed(1)} a throw in this half. It was ${gains(p1).toFixed(1)} before it.`, `They opened it up at halftime. ${qb} was at ${gains(p1).toFixed(1)} a throw in the first half, and it's ${gains(p2).toFixed(1)} since.`]) : t.say("adjust-pdown", [`They've put a lid on this passing game since halftime. Every time ${qb} dropped back before the half, it was ${gains(p1).toFixed(1)} yards. It's ${Math.max(0, gains(p2)).toFixed(1)} now.`, `${def} has changed the picture on ${qb} in this half, and he hasn't figured it out yet.`]))]);
        tag(up);
      }
    }
  }

  // What each side is calling now, next to what it was.
  if (m.period === 3 || m.period === 4) {
    const half = (team: number, h: 1 | 2) => m.book.seen.filter((s) => s.team === team && s.half === h);
    const share = (xs: { pass: boolean }[]) => xs.filter((s) => !s.pass).length / Math.max(1, xs.length);
    const [b, a] = [half(o, 1), half(o, 2)];
    if (b.length >= 14 && a.length >= 10 && Math.abs(share(a) - share(b)) >= 0.24) {
      const [was, now] = [Math.round(100 * share(b)), Math.round(100 * share(a))];
      add(`switch-run:${o}`, 74, () => [C(now > was ? t.say("switch-run", [`Here's your halftime adjustment. ${off} ran it ${was} percent of the time in the first half. Since then, ${now} percent. Somebody in that room said, "Let's go hit them."`, `${off} came out of the locker room a running team. It was ${was} percent before the half. It's ${now} percent now.`]) : t.say("switch-pass", [`They've thrown the plan out. ${off} ran it ${was} percent of the time in the first half. Since then, it's ${now}.`, `Look how different ${off} is in this half. They went from ${was} percent runs to ${now}. They've decided ${qb} is going to win it or lose it.`]))]);
    }
    const [pb, pa] = [b.filter((s) => s.pass), a.filter((s) => s.pass)];
    if (pb.length >= 9 && pa.length >= 9) {
      const part = (xs: typeof pb, key: "blitz" | "man" | "pressured") => xs.filter((s) => s[key]).length / xs.length;
      const pct = (x: number) => Math.round(100 * x) || "zero";
      const blitz = [part(pb, "blitz"), part(pa, "blitz")];
      if (Math.abs(blitz[1] - blitz[0]) >= 0.28) add(`switch-blitz:${o}`, 76, () => [C(blitz[1] > blitz[0] ? t.say("switch-blitz", [`${def} changed something at halftime, and I love it. They blitzed ${pct(blitz[0])} percent of the time in the first half. Now it's ${pct(blitz[1])}. They've decided to go get him.`, `You see all these people coming? They weren't, before the half. ${pct(blitz[0])} percent then, ${pct(blitz[1])} now. That's ${def} turning up the heat.`]) : t.say("switch-sit", [`${def} has quit blitzing. It was ${pct(blitz[0])} percent in the first half, and it's ${pct(blitz[1])} since. They'd rather make ${qb} be patient.`, `Everybody's sitting back now. ${def} sent extra people ${pct(blitz[0])} percent of the time before the half. Since then, ${pct(blitz[1])}. That's a coach who didn't like what he saw.`]))]);
      const man = [part(pb, "man"), part(pa, "man")];
      if (Math.abs(man[1] - man[0]) >= 0.32) add(`switch-man:${o}`, 74, () => [C(man[1] > man[0] ? t.say("switch-man", [`Watch the corners. ${def} played man ${pct(man[0])} percent of the time in the first half. It's ${pct(man[1])} now. They went in there and decided to get up in somebody's face.`]) : t.say("switch-zone", [`They've gone to zone, Al. ${def} was in man ${pct(man[0])} percent of the time before the half, and ${pct(man[1])} since. Everybody's got his eyes on ${qb} now.`]))]);
      const heat = [part(pb, "pressured"), part(pa, "pressured")];
      if (Math.abs(heat[1] - heat[0]) >= 0.28) add(`switch-heat:${o}`, 72, () => [C(heat[1] > heat[0] ? t.say("switch-heat", [`${qb} had time in the first half. He doesn't have it anymore. ${pct(heat[0])} percent pressure before, ${pct(heat[1])} since.`, `That pass rush found something at halftime. They're getting to ${qb} on ${pct(heat[1])} percent of his dropbacks now. It was ${pct(heat[0])}.`]) : t.say("switch-calm", [`Give that line some credit. ${qb} was under pressure ${pct(heat[0])} percent of the time in the first half. Since then, ${pct(heat[1])}. Somebody fixed it.`, `They've cleaned it up in front of ${qb}. ${pct(heat[0])} percent pressure before the half, ${pct(heat[1])} after. That's a good fifteen minutes' work.`]))]);
    }
  }

  // ---- What they do on 1st down ----
  const firsts = mine.filter((r) => r.downs!.down === 1);
  if (firsts.length >= 9 && rec.downs.down === 1) {
    const share = firsts.filter((r) => r.kind === "Run").length / firsts.length;
    if (share >= 0.72 && firsts.slice(-3).every((r) => r.kind === "Run")) add(`first-run:${o}`, 60, () => [C(t.say("first-run", [`You can set your watch by it. First down, ${off} runs the football. ${Math.round(share * 100)} percent of the time today.`, `If you're ${def}, why are you playing pass on first down? ${Math.round(share * 100)} percent of the time, they hand it off.`]))]);
    if (share <= 0.25 && rec.kind === "Pass") add(`first-pass:${o}`, 56, () => [C(t.say("first-pass", [`First down has been a throwing down all day for ${off}. They're not trying to establish anything. They're trying to score.`, `Everybody says run it on first down. ${off} did not get the memo.`]))]);
  }
  const thirds = mine.filter((r) => r.downs!.down === 3);
  if (thirds.length >= 6 && rec.downs.down === 3 && !rec.converted) {
    const far = mean(thirds.map((r) => r.downs!.distance));
    if (far >= 8.5 && !rec.converted && rec.yards < rec.downs.distance) add(`far:${o}`, 66, () => [C(t.say("far", [`Everybody's going to talk about 3rd down. It's not 3rd down, it's what happens before it. They're averaging ${round(far)} yards to go.`, `You live in 3rd and long, you die in 3rd and long. That's ${off} today.`]))]);
  }

  // ---- Under pressure, against the blitz, man or zone ----
  const seen = m.book.seen.filter((s) => s.team === o && s.pass);
  const halves = (key: "pressured" | "blitz" | "man"): [typeof seen, typeof seen] => [seen.filter((s) => s[key]), seen.filter((s) => !s[key])];
  if (rec.kind === "Pass" && seen.length >= 14) {
    const [hot, clean] = halves("pressured");
    const done = (xs: typeof seen) => xs.filter((s) => s.complete).length;
    if (hot.length >= 5 && clean.length >= 7 && done(clean) / clean.length - done(hot) / hot.length >= 0.35)
      add(`pressure:${o}`, 74, () => [C(t.say("pressure-split", [`Here's the whole game right here. Leave ${qb} alone, he's ${done(clean)} of ${clean.length}. Get somebody near him, and he's ${done(hot)} of ${hot.length}.`, `I went back and charted it. When ${qb} has a clean pocket, ${done(clean)} for ${clean.length}. When they move him off his spot, ${done(hot)} for ${hot.length}. So go get him!`]), 0.4)]);
    const [blitz, four] = halves("blitz");
    if (blitz.length >= 5 && four.length >= 5) {
      const d = mean(blitz.map((s) => s.yards)) - mean(four.map((s) => s.yards));
      if (d >= 3 && mean(blitz.map((s) => s.yards)) >= 6.5) add(`blitz-burn:${o}`, 70, () => [C(t.say("blitz-burn", [`I'd stop blitzing if I were ${def}. ${upper(times(blitz.length))} they've sent extra people, and ${qb} is getting ${round(mean(blitz.map((s) => s.yards)))} yards a throw against it. He wants you to come.`, `Every time ${def} brings an extra man, ${qb} finds the guy he left. You're just doing the work for him.`]))]);
      if (d <= -3.5 && rec.yards <= 3 && blitz.filter((s) => s.pressured).length >= 3) add(`blitz-works:${o}`, 70, () => [C(t.say("blitz-works", [`When they come after ${qb}, he's got nothing. ${yards(round(Math.max(0, mean(blitz.map((s) => s.yards)))))} a play against the blitz. I'd bring somebody every single down.`, m.lead < 14 && `The blitz is eating ${off} alive. Until somebody picks it up, why would you ever sit back?`]))]);
    }
    const [man, zone] = halves("man");
    if (man.length >= 6 && zone.length >= 6) {
      const [a, b] = [mean(man.map((s) => s.yards)), mean(zone.map((s) => s.yards))];
      if (Math.abs(a - b) >= 4 && Math.max(a, b) >= 7 && rec.yards >= 7) add(`shells:${o}`, 66, () => [C(a > b ? t.say("man-burn", [`${def} can't play man against these guys. ${round(a)} yards a throw when they try it, ${round(b)} when they sit in zone. Somebody's losing that race every time.`, `You want to know why ${off} likes man coverage? They're getting ${round(a)} yards a throw against it.`]) : t.say("zone-burn", [`${qb} is just picking this zone apart. ${round(b)} yards a throw against it. Against man? ${round(a)}. I'd get up in their faces.`, `There are holes in that zone, and ${qb} knows where every one of them lives.`]))]), tag(true);
    }
  }

  // ---- One man's share ----
  const targets = new Map<number, number>();
  for (const r of passes) {
    const id = /^Pass (?:to|dropped by|broken up.*?to) \{(\d+)\}/.exec(r.text)?.[1];
    if (id) targets.set(Number(id), (targets.get(Number(id)) ?? 0) + 1);
  }
  const all = [...targets.values()].reduce((a, b) => a + b, 0);
  const top = [...targets].sort((a, z) => z[1] - a[1])[0];
  if (top && all >= 14 && top[1] / all >= 0.38 && m.man(m.result?.target)?.id === top[0]) {
    const p = m.desk.men.get(top[0]);
    if (p) add(`share:${p.id}`, 68, () => [C(t.say("share", [`${upper(count(top[1]))} of ${qb}'s ${all} throws have gone to ${p.last}. Everybody in the stadium knows where the ball's going.`, `There's a progression on every pass play, first read, second read, third read. For ${qb} today, they're all ${p.last}.`, `${qb} to ${p.last} again. I don't think he's made eye contact with anybody else since warmups.`]))]);
  }
  if (targets.size >= 7 && all >= 18 && rec.kind === "Pass" && rec.yards >= 8) add(`spread:${o}`, 50, () => [C(t.say("spread", [`That's ${targets.size} different guys ${qb} has thrown it to. Who do you double? You can't double everybody.`, `He's sharing it, isn't he? ${targets.size} different targets today. That drives a coordinator crazy.`]))]);

  // ---- Where they start, and how long they've been out there ----
  const ds = drives(m.book.log);
  const from = (team: number) => ds.filter((d) => d.team === team).map((d) => d.from);
  const [a, b] = [from(o), from(m.d)];
  if (a.length >= 5 && b.length >= 5 && mean(a) - mean(b) >= 12) add(`field:${o}`, 62, () => [C(t.say("field", [`Nobody puts this on a graphic, but ${off} is starting its drives at the ${mean(a) <= 50 ? round(mean(a)) : 100 - round(mean(a))}. ${def}'s starting at the ${round(mean(b))}. That's like spotting somebody a first down every time out.`, `The hidden yards in this game all belong to ${off}. They keep starting with a short field, and ${def} keeps starting from its own end.`]))]);
  const faced = mine.length;
  if (m.period >= 3 && faced >= 48 && faced - m.book.log.filter((r) => r.team === m.d && r.downs).length >= 14 && rec.yards >= 6)
    add(`tired:${m.d}`, 70, () => [C(t.say("tired", [`This is where it catches up with you. ${faced} snaps that ${def} defense has been out there for. They're gassed, Al.`, `That's ${faced} plays now for this ${def} defense. You're not out-schemed at this point, you're just tired.`]))]);

  // ---- Two plays ----
  const bigs = [...mine].sort((x, y) => y.yards - x.yards).slice(0, 2);
  const total = mine.reduce((n, r) => n + r.yards, 0);
  if (mine.length >= 30 && bigs[1].yards >= 20 && bigs[0].yards + bigs[1].yards >= 0.38 * total) {
    const rest = (total - bigs[0].yards - bigs[1].yards) / (mine.length - 2);
    if (rest <= 4.2) add(`two-plays:${o}`, 64, () => [C(t.say("two-plays", [`Take away two snaps, and ${off} is getting ${rest.toFixed(1)} yards a play. That's the thing about this league. You can be perfect for ${mine.length - 2} plays.`, `${def} has played this about as well as you can, except for two snaps. Those two were ${round(bigs[0].yards + bigs[1].yards)} yards.`]))]);
  }
  return ideas;
}
