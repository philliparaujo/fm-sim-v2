// What Collinsworth makes of the coaches: a punt he'd have gone for, a run
// on 3rd and 12, a throw that stops the clock for the other side. On 4th
// down he goes by what each choice was worth (`sim::ep`, sent along with
// the play as `Moment.fourth`): he speaks up when it wasn't close, or when
// it was so close that there's no answer. The rest is common sense, and
// it's only said when it went wrong.

import type { Idea, Turn } from "./color.ts";
import { LAB } from "./lab.ts";
import type { Moment } from "./moment.ts";
import { count, round, some, upper } from "./words.ts";

const C = (text: string, energy = 0.35): Turn => ({ who: 1, text, energy });
const P = (text: string, energy = 0.25): Turn => ({ who: 0, text, energy });

/** Expected points a 4th-down choice has to cost before he complains, and under which it's a coin flip. */
const COSTLY = 0.45;
const CLOSE = 0.2;
/** About the longest field goal anybody counts on, in yards from a team's own goal line. */
const RANGE = 63;

export function decisions(m: Moment): Idea[] {
  const r = m.result;
  const rec = m.rec;
  if (!r || !rec) return [];
  const t = m.talk;
  const ideas: Idea[] = [];
  const add = (key: string, score: number, make: () => Turn[], again?: number) => ideas.push({ key: `coach-${key}`, score, make, again });
  const off = m.offense.city;
  const def = m.defense.city;
  const d = m.downs;
  const behind = -m.lead;
  const outs = m.info.timeouts[m.o];

  // ---- Kicking it away, behind and late ----
  if (m.kick === "Kickoff" && m.period === 4 && behind > 0 && behind <= 16 && m.clock <= 200)
    add("deep", 92, () => [C(t.say("coach-deep", [outs > 0 && `I like that they kicked it deep. They have ${some(outs, "timeout")}. One stop, and ${off} has the ball back. An onside kick works about one time in ten.`, `No onside kick, and that's the right call. Trust your defense. Those things work about one time in ten.`, `They're telling that defense, go win us the game. I'd rather do that than bet it all on a bounce.`]), 0.45)]);
  if (r.kick?.kind === "Onside")
    add("onside", 90, () => [C(r.kick!.outcome === "Recovered" ? t.say("coach-onside-got", [`That works one time in ten! One! And they picked today!`, `You practice that every Friday, and it never works, and then it does.`]) : t.say("coach-onside-no", [`They were out of time to do it any other way. You kick it deep, and you never see the ball again.`, `It's one in ten, Al. It's a prayer with a tee under it. But they had to try it.`]), 0.55)]);

  // ---- Going for two ----
  if (m.info.situation.startsWith("2-point")) {
    const lead = m.lead;
    const why = lead === -2 ? (rec.score.join() === rec.before.join() ? "That would've tied it. They had to try, and they're still two behind." : "They needed two to tie it, and they got two. That's a big play that doesn't feel like one.") : lead === -5 ? "You're down five. Get two, and a field goal ties it." : lead === -1 ? "A kick ties it. They wanted more than that." : lead === 1 ? "Up one, a field goal beats you. Up three, it only ties you." : lead === 5 ? "You're up five, and you want it to be seven. That's all that is." : lead === -10 ? "Down ten, and if they get it, it's a one-score game. That's the chart talking." : lead === 12 ? "Twelve up isn't much. Get two, and it takes two touchdowns to catch you. That's the chart talking." : "";
    if (why) add("two", 88, () => [C(why, 0.45)]);
  }
  if (!d) return ideas;
  const need = d.goal ? "goal" : d.distance;
  const fourth = `4th and ${need}`;

  const v = m.fourth;

  // ---- 4th down, when it's the clock that decides ----
  const late = m.period === 4 && m.clock <= 420;
  const scores = (x: number) => Math.ceil(Math.max(0, -x) / 8);
  if (d.down === 4 && m.kick === "Field Goal" && m.period === 4 && m.clock <= 600 && behind > 11 && rec.score[m.o] > rec.before[m.o] && scores(m.lead) === scores(m.lead + 3))
    add("three", 92, () => [C(t.say("coach-three", [`I don't know what that does for you. It was ${count(scores(m.lead))} scores before the kick, and it's ${count(scores(m.lead))} scores now.`, `You take the three, and you still need ${count(scores(m.lead))} scores. I'd have gone for the touchdown.`]), 0.45)]);
  if (d.down === 4 && m.kick === "Punt" && late && behind >= 9 && behind <= 16 && !v) add("giveup", 92, () => [C(t.say("coach-giveup", [`You can't punt there. They're down ${count(behind)}, with ${m.clock < 90 ? "no time" : `${some(Math.round(m.clock / 60), "minute")}`} left. When were they planning to get it back?`, `Down ${count(behind)}, this late, and they punt. I'd have to have a talk with somebody about that.`]), 0.5)]);
  if (d.down === 4 && late && m.lead > 0 && m.lead <= 8 && !r.kick)
    add("bold", 99, () => [C(rec.converted ? t.say("coach-bold", [`Do you know how brave that is? Miss that, and ${def} has the ball with a chance to win. They didn't miss.`, `That's the decision of the game. They could've punted, and instead they never gave ${def} the ball.`]) : t.say("coach-bold-no", [`You've got the lead! Punt it! Now ${def} has the ball, and all the time it needs.`, `That's the one they'll talk about. They had the lead, and they gave ${def} a short field.`]), 0.6)]);

  if (d.down === 4 && m.period === 4 && m.clock <= 300 && behind > 0 && behind <= 16 && !m.kick && !rec.converted && rec.score.join() === rec.before.join())
    add("stand", 99, () => [C(t.say("coach-stand", [`${off} had to have that one. On 4th down, with the game on it, ${def} gave them nothing.`, `That's the stop of the night. ${def} knew it was 4th down, they knew what it meant, and they went and got it.`, `You get one shot at it, and ${off} just used it.`]), 0.6)]);

  // ---- 4th down ----
  if (d.down === 4 && v) {
    const kick = v.field_goal ?? -99;
    const points = (x: number) => x.toFixed(1);
    if (m.kick === "Punt") {
      const lost = v.go - v.punt;
      if (lost >= COSTLY && v.go > kick)
        add("punt", 90, () => [
          C(t.say("coach-punt", [
            `I don't like that one bit. ${fourth}, and they punt? ${LAB} says they gave away ${points(lost)} points by not going for it.`,
            `You can't punt there! It's ${fourth}! You have an offense! Use the offense!`,
            `${fourth}, and ${off} sends out the punter. The numbers say go, and it's not close.`,
            `That's a scared call, Al. ${fourth} ${d.yard >= 50 ? "in their territory" : "near midfield"}, and you hand it over? I'd want that one back.`,
          ]), 0.5),
          ...(t.chance(0.6) ? [P(t.say("coach-punt-al", [`I'm sure he'll return your call.`, `You'd go for it in your own end zone.`, `The punter thought it was a fine idea.`, `I knew a punter once who'd have agreed with him.`]))] : []),
        ]);
      else if (Math.abs(lost) < CLOSE) add("punt-close", 64, () => [C(t.say("coach-toss", [`That was a coin flip, by the numbers. Go or punt, it comes out the same. I'd have gone, but I'm fun.`, `I ran that one, and it's dead even. So if you're yelling at your television about the punt, you can stop.`]))], 40);
    } else if (m.kick === "Field Goal") {
      const lost = v.go - kick;
      if (lost >= COSTLY)
        add("settle", 86, () => [C(rec.score.join() === rec.before.join() ? t.say("coach-settle-miss", [`And now you've got nothing. ${fourth}, and you settled, and you didn't even get the settling.`, `That's why I'd have gone for it. ${fourth}! You miss a kick there, and you wonder about it all week.`]) : t.say("coach-settle", [`I know, it's three points. But ${fourth}? The analytics want you to go get seven, and so do I.`, `They took the three. I'd have left the offense out there. ${upper(points(lost))} points better, if you believe ${LAB}, and I do.`]), 0.45)]);
    } else if (r.kind === "Run" || r.kind === "Pass") {
      const lost = Math.max(v.punt, kick) - v.go;
      if (lost >= COSTLY && !rec.turnover)
        add("go", 92, () => [
          C(rec.converted ? t.say("coach-go-lucky", [`I wouldn't have done it. The numbers wouldn't have done it. And it worked, so what do we know?`, `The analytics said ${kick > v.punt ? "kick it" : "punt it"}. That's a coach going with his gut, and his gut just got a first down.`]) : t.say("coach-go", [`I'm usually the one yelling go. Not there. Not on ${fourth}. ${kick > v.punt ? "Take the points." : "Punt the football."}`, `That's too much to ask. ${fourth}, and you turn down ${kick > v.punt ? "three points" : "forty yards of field position"}. I'd call that greedy.`, `I love being aggressive. That wasn't aggressive, that was hopeful.`]), 0.5),
        ]);
      else if (rec.converted && v.go - Math.max(v.punt, kick) >= 0.8) add("go-good", 84, () => [C(t.say("coach-go-good", [`That's the math, right there. ${points(v.go - Math.max(v.punt, kick))} points better than kicking, per ${LAB}, and that's before you get it.`, `Good for that coach. Ten years ago everybody punts there. The numbers said go, and he listened.`]), 0.45)], 50);
    }
  }
  if (r.kick) return ideas;

  // ---- 3rd down ----
  const failed = d.down === 3 && !rec.converted && !rec.turnover;
  const nursing = m.period >= 4 && m.lead > 0;
  const pass = r.kind === "Pass" && !r.scramble;
  const deep = Number(m.last("Throw")?.x ?? m.info.los_x) - m.info.los_x;
  const hurry = m.twoMinute && m.lead <= 0;
  if (failed && r.kind === "Run" && !r.scramble && !m.has("Fumble") && d.distance >= 9 && r.yards < 6 && !nursing && !m.twoMinute)
    add("draw", 78, () => [
      C(t.say("coach-draw", [`3rd and ${d.distance}, and they run it. That's not a play call, that's a surrender.`, `I hate that. You've got ${d.distance} yards to go, and you hand it off? Take a shot. Throw it up. Do something.`, `So they gave up on 3rd and ${d.distance}. I know why. You don't want the sack, you don't want the pick. I still hate it.`]), 0.45),
      ...(t.chance(0.5) ? [P(t.say("coach-draw-al", [`The punter's been loosening up.`, `They call that playing for field position.`]))] : []),
    ], 30);
  if (failed && pass && r.air_yards !== null && d.distance >= 5 && r.air_yards <= d.distance - 3 && !r.throwaway && !nursing)
    add("sticks", 72, () => [C(t.say("coach-sticks", [`It's 3rd and ${d.distance}, and he throws it ${r.air_yards! < 1 ? "behind the line" : some(Math.max(1, round(r.air_yards!)), "yard")}${r.air_yards! < 1 ? "" : " down the field"}. You have to get to the sticks. That's a route problem before it's a throw problem.`, `Somebody has to run past the marker! You can't complete your way to a punt.`, `That's my pet peeve. 3rd and ${d.distance}, and everybody's route stops short of it. Who drew that up?`]))], 26);
  if (failed && d.distance <= 2 && !d.goal && pass && deep >= 16 && r.outcome === "Incomplete" && !hurry) add("greedy", 80, () => [C(t.say("coach-greedy", [`3rd and ${d.distance}, and they throw it ${round(deep)} yards down the field. Just get the first down! The bomb will be there on 1st and 10.`, `I love the long ball. Not on 3rd and ${d.distance}. You need a yard or two, and you've got five large men who'd love to get it for you.`]), 0.45)], 40);
  if (d.goal && d.distance <= 2 && d.down >= 2 && pass && r.outcome === "Incomplete" && !hurry) add("goal", 82, () => [C(t.say("coach-goal", [`You're at the ${d.distance}! Hand the ball to somebody and get out of the way!`, `${upper(count(d.distance))} ${d.distance === 1 ? "yard" : "yards"} from the goal line, and they throw it. I know it's a passing league, but come on.`]), 0.5)], 40);
  if (r.outcome === "Sack" && d.down === 3 && d.yard >= RANGE && m.endYard(m.o) < RANGE - 2) add("range", 84, () => [C(t.say("coach-range", [`That's the one thing you can't do there. They were in field goal range, and now they're not. Throw it away!`, `Three points, gone. You have to know where you are. Get rid of it, and kick the field goal.`]), 0.5)]);

  // ---- The clock ----
  if (nursing && m.lead <= 16 && m.clock <= 200 && pass && r.outcome === "Incomplete" && m.info.timeouts[m.d] < 3) add("clock", 88, () => [C(t.say("coach-clock", [`Why are you throwing it? You've got the lead! That stops the clock. That's a free timeout for ${def}.`, `Run the football! Every incompletion is forty seconds you just handed back to ${def}.`]), 0.55)], 20);
  if (m.period === 2 && m.clock <= 75 && m.clock >= 20 && outs >= 2 && r.kind === "Run" && m.book.recent(m.o, 2)[1]?.kind === "Run" && !r.scramble && r.yards < 8 && d.yard >= 25 && d.yard < 60) add("half", 74, () => [C(t.say("coach-half", [`They've got ${some(outs, "timeout")}, and they're running out the half. You're telling your own offense you don't trust it.`, `${m.clock} seconds and ${some(outs, "timeout")}? I'm trying to score. That's an eternity.`]), 0.4)]);
  return ideas;
}
