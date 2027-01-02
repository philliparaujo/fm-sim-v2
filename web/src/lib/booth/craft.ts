// How the work gets done, for the man who'd rather talk about that than
// the score: trick plays and fakes, where the quarterback is putting the
// ball, and who's getting blocked. All of it counts from what was seen
// (`Book.seen`) and the box score's lines for blocking, and it's held
// against what's usual in this sim (measured over simulated games): a ball
// is right on its aim about 4 times in 10, a line loses 9 percent of its
// pass blocks and 16 of its run blocks, and a runner gets 2.1 yards before
// anybody touches him.

import type { Idea, Turn } from "./color.ts";
import { standIn, type Man } from "./desk.ts";
import { LAB } from "./lab.ts";
import type { Moment } from "./moment.ts";
import { count, round, some, times, upper } from "./words.ts";

const C = (text: string, energy = 0.35): Turn => ({ who: 1, text, energy });
const P = (text: string, energy = 0.25): Turn => ({ who: 0, text, energy });

/** Yards in the air that make it a deep ball. */
const DEEP = 18;
const LINE = ["OL"];

// ---- Tricks ----

/** What to say of a play that wasn't what it looked like. */
export function tricks(m: Moment): Idea[] {
  const r = m.result;
  if (!r || m.kick) return [];
  const t = m.talk;
  const ideas: Idea[] = [];
  const add = (key: string, score: number, make: () => Turn[], again?: number) => ideas.push({ key, score, make, again });
  const n = round(r.yards);
  const good = n >= 8 || r.outcome === "Touchdown";
  const to = m.man(r.target);
  const kind = m.trick;
  if (kind) {
    const back = m.man(m.events.find((e) => e.type === "Handoff" || e.type === "Pitch")?.to);
    const what = kind === "flea" ? "flea flicker" : "halfback pass";
    const made = r.air_yards !== null && r.outcome !== "Interception";
    add("trick", 97, () =>
      made && good
        ? [
            C(t.say("trick-good", [
              `It's a ${what}! You hand it to ${back?.last ?? "the back"}, and eleven people on defense come running up to stop him. And then the ball goes over all their heads!`,
              `I have been waiting all season for that! They've had that ${what} in the drawer, and they picked the perfect time.`,
              `Watch the safeties. They see a run, they take two steps up, and that's all it takes. That's a ${what}, folks.`,
            ]), 0.7),
            P(t.say("trick-good-al", [`Somebody drew that up in the dirt when he was nine.`, `And every kid in the country is trying that tomorrow.`, `You seem pleased.`])),
          ]
        : r.outcome === "Sack"
          ? [C(t.say("trick-sack", [`That's the trouble with a ${what}. It takes forever, and that pass rush doesn't know it's supposed to be fooled.`, `They tried the ${what}, and nobody bought it. You've handed it off, you've got it back, and there's a man standing on your foot.`]), 0.5)]
          : made
            ? [C(t.say("trick-short", [`All that for ${n > 0 ? some(n, "yard") : "nothing"}! They went with the ${what}, and somebody on that defense stayed home.`]), 0.45)]
            : [C(t.say("trick-miss", [`They tried to get cute with the ${what}. I love the nerve. You only get to call that once, though, and now it's gone.`, `The ${what}! Oh, I wanted that to work so badly.`, `It was there to be had, too. You run a ${what}, you've got to hit it. ${m.defense.city} won't fall for it again.`]), 0.5), ...(t.chance(0.5) ? [P(t.say("trick-miss-al", [`Back in the drawer it goes.`, `So close to being a genius.`]))] : [])],
    );
  } else if (/^(PA |Boot)/.test(m.info.play) && r.kind === "Pass" && !r.scramble && r.air_yards !== null && n >= 12)
    add("fake", 74, () => [C(t.say("fake", [`That's the play fake. Watch the linebackers. They all take one step toward the run, and ${to?.last ?? "he"} is behind them before they can turn around.`, `He never handed it off, and half that defense tackled ${m.man(6)?.last ?? "the back"} anyway. That's how you get ${to?.last ?? "a man"} that open.`, `You run the ball all day so that you can do that. It looks just like the run, and then it isn't.`]), 0.45)], 30);
  else if (/Jet/.test(m.info.play) && r.kind === "Run" && n >= 9) add("jet", 70, () => [C(t.say("jet", [`That's the jet sweep. He's already at full speed when he gets the ball, and everybody else is standing still. It's not fair.`, `You put a fast man in motion and hand it to him on the run. By the time that end turns his head, he's looking at the back of a jersey.`]), 0.45)], 40);
  return ideas;
}

// ---- The quarterback's aim ----

const MISS: Record<string, string> = { high: "high", overthrown: "long", low: "low", underthrown: "short", behind: "behind his man", ahead: "out in front of his man", wide: "wide" };

export function accuracy(m: Moment): Idea[] {
  const r = m.result;
  const qb = m.man(5);
  if (!r || m.kick || !qb || qb.group !== "QB" || m.trick === "hb") return [];
  const t = m.talk;
  const ideas: Idea[] = [];
  const add = (key: string, score: number, make: () => Turn[], tone?: boolean, again?: number) => ideas.push({ key, score, make, again, ...(tone === undefined ? {} : { tone: { id: qb.id, good: tone } }) });
  const all = m.book.seen.filter((s) => s.team === m.o && s.pass && s.placed !== null && s.passer === qb.id);
  const e = m.last("Throw");
  const to = m.man(r.target);
  const caught = r.air_yards !== null && r.outcome !== "Interception";
  const deep = e ? Number(e.x) - m.info.los_x : 0;
  const placed = String(e?.placement ?? "");
  const n = round(r.yards);
  const Q = qb.last;

  // ---- This one ----
  if (e && to && caught && n >= 7) {
    if (placed === "on target" && deep >= 20)
      add("dime", 78, () => [C(t.say("dime", [`${round(deep)} yards in the air, and ${to.last} never had to break stride. You can't throw a football any better than that.`, `That ball came down right over his shoulder. ${round(deep)} yards! ${Q} could've dropped that in a coffee cup.`, `There are maybe a handful of people on earth who put it there from ${round(deep)} yards away. ${Q} just did.`]), 0.55)], true, 16);
    else if (["behind", "high", "low", "underthrown"].includes(placed) && (r.separation ?? 9) < 4)
      add("bail", 68, () => [C(placed === "behind" ? t.say("bail-behind", [`That ball was behind him! ${to.last} has to stop, reach back, and take it off his hip. That's the receiver making the quarterback look good.`]) : placed === "high" ? t.say("bail-high", [`${to.last} went up the ladder for that. It's a high throw, and he made it a good one.`]) : t.say("bail-low", [`That's not a great throw. ${to.last} had to go get it. Coach ${to.last} up all you want, you can't teach that.`, `${Q} left that one short, and ${to.last} bailed him out. He owes him dinner.`]), 0.45)], undefined, 18);
  }

  // ---- And all of them ----
  const on = all.filter((s) => s.placed === "on target").length;
  const tried = all.length;
  const line = `${m.stat(qb.id, "completions")} of ${m.stat(qb.id, "pass_attempts")}`;
  if (tried >= 12) {
    const share = on / tried;
    if (share >= 0.62 && caught) add("aim", 76, () => [C(t.say("aim-up", [`I've been charting where the ball ends up, not just who catches it. ${Q} has put ${on} of ${tried} right on the money today. ${share >= 0.66 ? "That's as accurate as it gets." : "Most days you're lucky to get four in ten."}`, `Forget the completions, look at the spots. ${on} of ${tried} throws from ${Q} have been right on target, and around the league it's about four in ten.`, `${Q} is ${line}, and it's better than that. Nearly all of them have been right between the numbers.`]), 0.45)], true);
    if (share <= 0.26 && !caught) add("aim", 76, () => [C(t.say("aim-down", [`${Q} is ${line}, and that flatters him. ${upper(count(on))} of ${tried} throws have been where he wanted them. ${on < 4 ? "That's it." : ""}`.trim(), `I've been charting the throws. ${upper(count(tried - on))} of ${tried} have been off the mark. His receivers are working overtime out there.`]))], false);
  }
  const kind = placed in MISS ? placed : "";
  const same = kind ? all.filter((s) => s.placed === kind || (kind === "high" && s.placed === "overthrown") || (kind === "overthrown" && s.placed === "high")).length : 0;
  if (!caught && kind && kind !== "wide" && same >= 4)
    add("sail", 76, () => [C(kind === "high" || kind === "overthrown" ? t.say("sail", [`That's ${count(same)} that have sailed on ${Q}. When the ball goes high, it's the feet. He's falling away from it.`, `High again. ${upper(count(same))} of them now. ${Q} is throwing off his back foot, and the ball just takes off on him.`]) : t.say("sail-other", [`That's ${count(same)} balls now that ${Q} has thrown ${MISS[kind]}. It's the same miss every time, so at least he knows what to fix.`, `${upper(MISS[kind])} again. ${upper(count(same))} times today. That's timing, Al. He and his receivers aren't on the same clock.`]))], false);
  const bombs = all.filter((s) => (s.deep ?? 0) >= DEEP);
  const hit = bombs.filter((s) => s.complete).length;
  if (deep >= DEEP && bombs.length >= 4) {
    if (hit / bombs.length >= 0.6 && caught) add("bombs", 80, () => [C(t.say("bombs-up", [`${Q} is ${hit} for ${bombs.length} today on balls thrown ${DEEP} yards or more. Most days you're happy with one out of three.`, `That's ${count(hit)} deep ones he's hit. ${hit} for ${bombs.length}! If you're ${m.defense.city}, you have to back up, and then you can't stop the run.`]), 0.5)], true);
    if (hit / bombs.length <= 0.2 && !caught) add("bombs", 74, () => [C(t.say("bombs-down", [`The deep ball isn't there for ${Q} today. ${hit || "Zero"} for ${bombs.length} when he throws it ${DEEP} yards or more.`, `They keep taking the shot, and they keep missing. ${hit || "Zero"} for ${bombs.length} down the field. ${m.defense.city} is going to stop worrying about it.`]))], false);
  }
  // What he's throwing into.
  const [sum, got] = [all.reduce((s, x) => s + (x.odds ?? 0), 0), all.filter((s) => s.complete).length];
  if (tried >= 14 && caught && got - sum >= 2.5) add("over", 76, () => [C(t.say("over-expected", [`${LAB} says an average quarterback completes about ${round(sum)} of the throws ${Q} has made today. He's completed ${got}.`, `I like this one. On the throws ${Q} has tried, you'd expect ${round(sum)} catches. They have ${got}. That's the difference between good and special.`]), 0.4)], true);
  if (tried >= 14 && !caught && sum - got >= 2.5) add("over", 74, () => [C(t.say("under-expected", [`${Q} has ${got} completions, and ${LAB} says an average quarterback has about ${round(sum)} of them. There are plays out there, and he's leaving them.`]))], false);
  return ideas;
}

// ---- Up front ----

/** Blocks tried and lost by a side's linemen, and by each of them. */
function front(m: Moment, team: number) {
  const men = (m.after ?? m.before).players[team]
    .map((l) => ({ p: m.desk.men.get(l.id), pass: l.pass_blocks ?? 0, beaten: l.pass_blocks_lost ?? 0, run: l.run_blocks ?? 0, shed: l.run_blocks_lost ?? 0, pressures: l.pressures_allowed ?? 0, sacks: l.sacks_allowed ?? 0 }))
    .filter((x): x is typeof x & { p: Man } => !!x.p && LINE.includes(x.p.group));
  const sum = (k: "pass" | "beaten" | "run" | "shed") => men.reduce((n, x) => n + x[k], 0);
  return { men, pass: sum("pass"), beaten: sum("beaten"), run: sum("run"), shed: sum("shed") };
}

export function blocking(m: Moment): Idea[] {
  const r = m.result;
  if (!r || m.kick || (r.kind !== "Pass" && r.kind !== "Run")) return [];
  const t = m.talk;
  const ideas: Idea[] = [];
  const add = (key: string, score: number, make: () => Turn[], again?: number) => ideas.push({ key, score, make, again });
  const n = round(r.yards);
  const Q = m.man(5)?.last ?? "the quarterback";
  const off = m.offense.city;
  const def = m.defense.city;
  const run = r.kind === "Run" && !r.scramble;
  const line = front(m, m.o);
  const box = (m.after ?? m.before).stats[m.o];
  const qb = m.man(5);
  const seen = m.book.seen.filter((s) => s.team === m.o);

  // ---- This one ----
  const who = m.man(r.carrier);
  if (run && who && n >= 6 && r.run_sheds === 0 && (r.run_blocked ?? 0) >= 5)
    add("held-up", 70, () => [C(t.say("held-up", [`${upper(count(r.run_blocked!))} blocks on that play, and nobody got off a single one of them. ${who.last} just had to follow the big people.`, `Count the blocks. There are ${count(r.run_blocked!)} of them, and every one of them's still going when ${who.last} runs by.`, `Nobody shed a block! Not one! You do that, and I don't care who's carrying it.`]), 0.45)], 24);
  if (run && n <= 1 && r.run_sheds >= 3) add("blown-up", 68, () => [C(t.say("blown-up", [`${upper(count(r.run_sheds))} different ${def} men got off their blocks there. You can't run on that. You can't do anything on that.`, `That line just got caved in. ${upper(count(r.run_sheds))} guys shed a block, and they all met at the ball.`]), 0.45)], 24);
  const held = r.time_to_throw ?? 0;
  if (r.kind === "Pass" && r.pass_rushers >= 4 && r.rush_wins === 0 && r.pressure === null && held >= 2.8 && n >= 9)
    add("pocket", 66, () => [C(t.say("pocket", [`${upper(count(r.pass_rushers))} men rushed on that, and not one of them won. ${Q} had ${held.toFixed(1)} seconds and nobody near him. That's five blocks, all of them good.`, `Look at that pocket. You could hold a wedding in there. ${upper(count(r.pass_rushers))} rushers, and nobody got home.`]), 0.4)], 30);

  // ---- The line as a whole ----
  const won = (lost: number, of: number) => Math.round(100 * (1 - lost / Math.max(1, of)));
  const pass = r.kind === "Pass";
  /** It says something of the quarterback's day, too. */
  const say2 = (good: boolean, key: string, score: number, make: () => Turn[]) => ideas.push({ key, score, make, ...(qb ? { tone: { id: qb.id, good } } : {}) });
  if (pass && line.pass >= 75) {
    const share = won(line.beaten, line.pass);
    // (It doesn't sound like much if he's been on the ground all day.)
    if (share >= 95 && r.pressure === null && box.sacks <= 1 && box.interceptions <= 1 && n >= 5) say2(true, `line-pass:${m.o}`, 76, () => [C(t.say("line-pass-up", [`${LAB} grades every block. That ${off} line has won ${share} percent of them in pass protection today. ${share} percent! Somebody send those men a cake.`, `${upper(count(line.beaten))} ${line.beaten === 1 ? "time" : "times"} all day, somebody has beaten a ${off} lineman on a pass. Out of ${line.pass} blocks! I may cry.`, `${off} has ${line.pass} pass blocks today, and they've lost ${count(line.beaten)}. That's the whole offense, right there. Everything else is decoration.`, `You want to know why ${Q} has had so much time? His line has won ${share} percent of its pass blocks. Nobody's laying a hand on him.`])), ...(t.chance(0.4) ? [P(t.say("line-al", [`I had a feeling this was coming.`, `And here are the linemen, right on time.`]))] : [])]);
    if (share <= 85 && (r.pressure !== null || r.outcome === "Sack")) say2(false, `line-pass:${m.o}`, 78, () => [C(t.say("line-pass-down", [`This ${off} line is losing ${100 - share} percent of its pass blocks, per ${LAB}. That's about one man beaten on nearly every throw.`, `It's hard to run an offense like this. They've been beaten on ${line.beaten} pass blocks already. ${Q} is dropping back into traffic.`]))]);
  }
  if (run && line.run >= 60) {
    const share = won(line.shed, line.run);
    if (share >= 89 && n >= 5 && box.rush_yards >= 4.3 * box.rushes) add(`line-run:${m.o}`, 74, () => [C(t.say("line-run-up", [`The ${off} line has won ${share} percent of its run blocks today. That's why every one of these is 2nd and short.`, `They're moving people, Al. ${share} percent of their run blocks are wins, per ${LAB}. That's just one group being bigger and meaner than the other.`]))]);
    if (share <= 78 && n <= 2) add(`line-run:${m.o}`, 74, () => [C(t.say("line-run-down", [`${def} keeps getting off blocks. ${line.shed} times already today. There's a hole, and then there's a hand in it, and then there isn't a hole.`, `It isn't the back. The ${off} line is losing ${100 - share} percent of its run blocks. Nobody runs behind that.`]))]);
  }
  const runs = seen.filter((s) => !s.pass && s.clean !== null);
  if (run && runs.length >= 12) {
    const clean = runs.reduce((s, x) => s + x.clean!, 0) / runs.length;
    if (clean >= 3 && n >= 5) add(`push:${m.o}`, 72, () => [C(t.say("push-up", [`${off} is getting ${clean.toFixed(1)} yards on the ground before anybody makes contact. Most lines get you about two. The rest is gravy.`]))]);
    if (clean <= 1.3 && n <= 3) add(`push:${m.o}`, 72, () => [C(t.say("push-down", [`There's somebody in the backfield on every one of these. ${off} is getting ${Math.max(0, clean).toFixed(1)} yards before contact. You can't even get started.`]))]);
  }

  // ---- One of them ----
  for (const x of line.men) {
    const sacked = r.outcome === "Sack" && x.sacks >= 2;
    const cost = sacked ? `${count(x.sacks)} sacks` : `${count(x.pressures)} pressures`;
    if (pass && x.pass >= 26 && x.beaten === 0 && x.sacks === 0 && box.sacks <= 2 && n >= 5 && r.pressure === null)
      add(`anchor:${x.p.id}`, 75, () => [C(t.say("anchor", [`Here's a name nobody's going to say tonight, so I will. ${x.p.name}. ${x.pass} snaps in pass protection, and he hasn't been beaten once.`, `${x.p.name} has blocked somebody on ${x.pass} pass plays, and he's won all ${x.pass}. You didn't notice him, and that's the best thing you can say about a lineman.`])), ...(t.chance(0.5) ? [P(t.say("anchor-al", [`His mother noticed.`, `I'm sure he's listening.`, `There. You've made his year.`]))] : [])]);
    // Whoever has just been beaten, again.
    const beat = m.events.filter((e) => e.type === "BeatBlock").at(-1);
    const on = m.man(beat?.blocker)?.id === x.p.id && (r.pressure !== null || r.outcome === "Sack");
    const by = m.man(beat?.rusher);
    if (on && by && (x.pressures >= 3 || sacked)) add(`leak:${x.p.id}`, 84, () => [C(t.say("leak", [`That's ${cost} now that ${x.p.last} has given up. They have to slide somebody over there.`, `${by.last} beats ${x.p.last}, and that's ${cost} on ${x.p.last}. Put a tight end next to the man!`]), 0.45)]);
  }
  return ideas;
}

// ---- Who isn't here ----

/** Somebody who's been busy because the man ahead of him is hurt. */
export function absent(m: Moment): Idea[] {
  const t = m.talk;
  const ideas: Idea[] = [];
  for (const s of m.desk.sides)
    for (const gone of s.missing) {
      const sub = standIn(s, m.desk.men, gone);
      if (!sub || m.hurt(sub.id)) continue;
      const v = (k: string) => round(m.stat(sub.id, k));
      const did = v("tackles") >= 4 ? some(v("tackles"), "tackle") : v("receptions") >= 3 ? some(v("receptions"), "catch", "catches") : v("rush_yards") >= 35 ? `${v("rush_yards")} yards` : v("cover_targets") >= 5 ? "" : null;
      if (did === null) continue;
      ideas.push({
        key: `absent:${sub.id}`,
        score: 64,
        make: () => [
          C(did
            ? t.say("absent", [`You keep hearing ${sub.last}'s name because ${gone.name} is hurt. That's ${did} for a man who wasn't supposed to play this much.`, `${s.city} doesn't have ${gone.name} today, and ${sub.last} has stepped in with ${did}. That's what depth is.`])
            : t.say("absent-cover", [`They've thrown at ${sub.last} ${times(v("cover_targets"))}. That's no accident. ${gone.name} is hurt, and ${m.side(s === m.desk.sides[0] ? 1 : 0).city} knows who's standing in his spot.`])),
        ],
      });
    }
  return ideas;
}

