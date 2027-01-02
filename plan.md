# FM Sim v2 — Plan

FM Sim v2 is a browser football management roguelike, rebuilt **from scratch in Rust** as an upgraded successor to [fm-sim](../fm-sim) (v1). v1 is a reference for ideas and lessons, not a codebase to port. Repo: `fm-sim-v2` (public, fresh history).

**Goals:**
- 11 players a side, with variable personnel.
- Realistic results.
- Fast simulation.
- Real one-on-one battles in the air, in the trenches and in the open field.
- A 3D ball that can bounce and roll.
- Adaptive play calling, plus a coach mode where you call plays in watched games.
- Special teams.
- Stamina, light injuries and depth.
- A base-roster-plus-draft team build.
- More engaging training.
- A broadcast-style camera.

§1A lists the decisions made. §1B lists the open questions.

---

## 0. What must carry over from v1 (constraints)

1. **Realistic results.** Strict tuning comes last (D13), but nothing should make realism impossible.
2. **Ratings at v1's level of complexity.**
   - Each attribute is a 0–1 rating, mapped by straight-line interpolation onto specific behavior settings.
   - Attributes are shown as letter grades.
   - OVR is a weighted average per role over a small set of attributes.
   - Some attributes are best below 100.
3. **The draft is fun and hard.**
   - Pools run out, with sharp drop-offs.
   - OVR is only an estimate of a player's real value in the sim.
   - The CPU drafts sensibly.
4. **Heavily replayable.** Every run starts with a fresh random league.
5. **Runs in the browser.** No backend; static deploy to GitHub Pages. Usable on a phone, as v1 is (D21).

---

## 1. Decisions

### 1A. Decided

| # | Topic | Decision |
|---|---|---|
| D1 | Language | **Rust from the ground up.** All game logic is Rust: play sim, league, rosters, draft, schedule, training, stats. It compiles to WASM for the browser and natively for the harness. |
| D2 / N1 / N10 | Relation to v1 | **Fresh repo, no history, no porting.** v1 is inspiration only. New mechanics are built in from the start, not bolted onto a v1-style sim. |
| D3 / N2 | UI | **Svelte 5 + TypeScript**, presentation only. It calls into the Rust WASM API. |
| D4 | Renderer | **Three.js with stylized tokens.** |
| D5 | Determinism | **Yes.** Seeded random numbers, fixed timestep, replays re-simulated from a seed. |
| D6 | Run structure | **One season per run.** The data model leaves room for multi-season play (ages and similar fields) without building it. |
| D7 / N7 | Coach mode | **In the first release.** Before each snap, for both offense and defense, you pick from **3 suggested calls**. The game pauses with a recommended default already selected. Coach mode can be turned off. A **random play-call mode** exists for testing and realism work. |
| D8 / N3 / N4 | League | **12 teams in 3 divisions of 4. 14 regular-season games:** a full round robin (11) plus a division round robin (3). **4-team playoff:** semifinals and a final, so 16 weeks in all. Only this preset ships; league shape lives in a config so other sizes stay possible in code. |
| D9 / N5 | Team build | Each team starts with a **random base roster**: equal total strength, but random strong and weak position groups. Then an **8–10 round snake draft** in random order, any position. **No cuts:** per-position roster caps prevent hoarding. The CPU drafts by **value over its current starter** plus pool urgency. Roster about **49**. |
| D10 | Attributes | **Decided as we go**, with many changes expected. Adding, renaming or removing an attribute must be cheap. |
| D11 | Repo | **`fm-sim-v2`, public.** |
| D12 / N6 | Personnel | **Offense: 11, 12, 21, 22, 10. Defense: 4-3, 4-2-5, 4-1-6.** Formations and personnel are data. The defense substitutes by offensive personnel and situation. |
| D13 | Realism | **Tuned late.** The harness measures from day one; target bands are enforced only in the final phase. |
| D14 / N8 | Ball on the ground | **Yes:** fumbles with a bouncing, rolling ball and recovery scrums; incomplete passes bounce (cosmetic); punts bounce and roll; muffs; onside kicks; blocked kicks recoverable. **No laterals.** |
| D15 | Penalties | **None.** |
| D16 / N9 | Injuries | **Light:** at most the rest of the game or 1–2 weeks. **On by default**, with a toggle. |
| D17 | Scouting fog | **None.** Ratings are shown exactly. |
| D18 | AI adaptation | **Situation + memory within a game.** |
| D19 | Overtime | **NFL rules.** Regular season: one 10-minute period, ties allowed. Playoffs: keep playing until someone wins. |
| D20 | Training | Game-plan prep, practice intensity, move unlocks. **No hidden potential.** |
| D21 | Mobile | Not designed for phones, but usable like v1. |
| O1 | Windows toolchain | **MSVC**: Visual Studio 2022 Build Tools with the C++ workload, plus Rust `stable-x86_64-pc-windows-msvc` and the `wasm32-unknown-unknown` target. |
| O2 | GitHub and license | **MIT.** You run `gh auth login` (it opens a browser). |
| O3 | Who writes the code | **Claude writes the code; you review behavior.** The code can be idiomatic and compact, but each module starts with a short header comment explaining its model and tuning knobs. |
| O4 | Second back (21/22 personnel) | **No FB position.** A "FB slot" on the depth chart, filled by an RB or TE. |
| O5 | Roster numbers | **40 base + a 9-round draft = 49** (35 + 9 = 44 until the round 4 playtest). About 150 prospects. Caps: QB 3, RB 4, WR 7, TE 4, OL 10, DL 9, LB 7, CB 7, S 5, K 1, P 1. |
| O6 | Team identity | **Generated each run:** fictional city + nickname + colors. |
| P1 | Git workflow | **Claude commits locally; you review and push.** Claude never pushes. |
| P2 | Length of a run | **Under 2 hours**, start to finish. |
| P3 | Coach-mode pacing | Coach mode covers only **your own team**, on offense and defense. Two settings: **(a) pause every snap** (the default) and **(c) pause only in situations you choose**, with the rest auto-called. No auto-accept timer. |
| P4 | Difficulty | **No difficulty settings.** CPU drafting and training are tuned once, for everyone. |
| P5 | Run history | **A local hall of fame**: past runs with record, result and top players. No unlocks or meta-progression. |
| P6 | Visual style | **A fresh design.** v1's look is too generic. Direction set in Q1. |
| Q1 | Visual direction | **Three looks, each where it fits.** **In game:** a TV broadcast package (bold condensed type, score bug, lower-thirds, team-color blocks). **Menus and roster screens:** tabletop, with players and prospects as cards. **Play calling, formations and depth charts:** film room / chalkboard (X's and O's, chalk-line routes). |
| Q2 | How games are consumed | Four options per game: **full game** (watch, coach mode if on), **full sim** (result only), **full sim with highlights**, and **key moments** (watch only the key moments of a full-length game). Games are always full length, so stats stay realistic. |
| Q3 | Name | **Keep "FM Sim".** |
| Q4 | Sound | **Full audio:** snap, catch and hit sounds, crowd reactions and menu sounds, with volume controls and mute. No music (removed in round 8). |
| R1 | Audio source | **Generated in the browser** (Web Audio): synthesized effects, crowd and menu sounds. No audio files, no licensing. |
| R2 | Card art | **No portraits for now:** name, number, position and grades on team colors. Card layout leaves room for avatars later. |
| S1 | In-season roster moves | **None.** The base roster plus the draft is final for the season; depth is the only insurance. |
| R3 | Key moments | Scoring plays and turnovers; 3rd and 4th downs; red-zone snaps; the last two minutes of each half; explosive plays (20+ yards passing, 15+ yards rushing); sacks. The rules are data, so they're easy to adjust. |

**Defaults (1C), accepted:**
- Units are yards and seconds; pixels exist only in the renderer.
- Physics at 30 Hz, decisions at 10 Hz.
- With injuries off, practice intensity only affects fatigue and growth.
- Saves go to versioned IndexedDB, one slot per run.

**Further defaults Claude will use unless you object:**
- The human controls **one team** per run.
- **Play-call modes** (set per game, and in the harness):
  - **Smart:** situation + memory; the AI default.
  - **Tendency:** team sliders only, ignoring the situation.
  - **Uniform:** fully random among legal calls.
  - Coach-mode suggestions come from Smart.
- **No weather or wind** in the first release.
- **Full NFL game structure:** 15-minute quarters, play clock runoff, timeouts, two-minute warning.
- **Watch controls** similar to v1's: speeds, sim to the end of the quarter or game, highlight reel, box scores, season stats and awards.

### 1B. Open decisions

**S1. Roster moves during the season** *(needed by Phase 6)*

With injuries on (D16) and no cuts (D9), the 49-player roster is all a team has for the season. Options:
- (a) **None.** The draft and base roster are final; depth is the only insurance. This is the purest roguelike version, and it makes depth matter most in the draft.
- (b) **A small free-agent pool.** Leftover undrafted prospects; you sign one only when a player at that position is injured, within the position caps.
- (c) Free agency and trades.
- *Recommendation:* **(a)**. Injuries are light (at most 1–2 weeks), so depth covers them, and the draft stays the single most important decision. (b) is cheap to add later if injuries feel punishing.

Remaining design choices are smaller, and Claude will raise them in the phase where they come up. Examples:
- Which scheme sliders you set (pass %, aggressiveness, blitz %, personnel usage).
- Depth-chart automation (auto-managed by default, with your overrides).
- Which debug overlays (zones, routes) are visible to players.
- Attribute changes (D10).

---

## 2. Lessons from v1

**Keep the ideas:**
- Each attribute is a straight-line mapping onto specific behavior settings.
- Letter grades based on how close a rating is to its ideal value, including attributes that are best below 100.
- OVR as a weighted average per role.
- Draft urgency based on how fast a position's pool drops off.
- Percentiles compared against the full distribution of possible players.
- Training with shrinking returns and a per-attribute weekly cap.
- Coverage structures as data.
- Highlight selection rules.
- Advanced stats: time to throw, pressure rate, separation, yards after catch, yards before and after contact.

**Avoid these:**
- **Speed** (v1 measured ~0.7 s per game):

| Share | Cause |
|---|---|
| ~26% | QB looking 300 ticks ahead on every route |
| ~11% | Garbage collection from per-tick objects |
| ~10% | Constant lookups |
| ~10% | Copying highlight frames |

- **Design:**
  - Global singletons.
  - Unseeded randomness.
  - Pixels as world units.
  - A new worker for every game.
  - Blocking modeled as a per-tick shed coin flip plus a teleport.
  - Catches decided by a single roll at landing, using fixed INT chances.
  - A ball carrier that can only steer.
  - Play calls from fixed sliders, ignoring the situation.
  - Special teams abstracted away.
  - Settings that do nothing (e.g. `lerp(r, 1, 1)`).

---

## 3. Architecture

```
fm-sim-v2/
├─ Cargo.toml                 (workspace)
├─ crates/
│  ├─ sim/        play & game simulation: physics, agents, duels, game flow
│  ├─ league/     ratings, rosters, base-roster gen, draft, schedule, training,
│  │              stamina/injury bookkeeping, stats, awards, percentiles, saves model
│  ├─ wasm/       wasm-bindgen API surface for the browser
│  └─ harness/    native CLI: run N seasons/games, report metrics, build EP table
└─ web/           Vite + Svelte 5 + TypeScript + Three.js
   ├─ workers/    persistent worker pool hosting the WASM module
   ├─ render/     scene, tokens, interpolator, camera director
   └─ ui/         draft, depth chart, training/game plan, schedule, stats, coach mode
```

**The sim:**
- A pure function: (rosters, depth charts, game plans, play-call mode, seed) → (result, box score, event log).
- No global state.
- One seeded random-number generator per game, split per play, so any play can be replayed on its own.
- Built for speed:
  - **Data layout:** player state stored as arrays of fields; no allocation per tick.
  - **Ratings:** converted once per game into flat settings.
  - **Routes:** curves built at the snap and sampled directly.
  - **Collisions:** 22 players means 231 pairs, so plain pairwise checks are fine.

**Two ways to run a game:**
- **Headless (workers):** the whole game runs inside WASM in one call and returns its results.
- **Watched:** step the game play by play, receive snapshots and events, and stop at **decision points** (pre-snap calls for coach mode, 4th downs, timeouts, 2-point tries) to accept answers from the UI.

**Replays and highlights:** each play stores its seed and pre-snap state, and is re-simulated when opened. No frame capture.

**Events:** snap, handoff, throw (with catch point), catch, tip, duel start/end, tackle, fumble, loose ball, recovery, kick, whistle.

**Data across the WASM boundary:**
- Structured data via serde.
- Per-tick snapshots as flat number arrays.

**Testing:**
- Unit tests on each resolver.
- Golden determinism tests: the same seed gives the same game.
- Harness runs in CI (reporting only until the realism phase).

**Performance target (estimate, to verify early):** at most ~50 ms per game on one core in WASM, so a 12-team regular season of 84 games takes roughly 1–2 s across workers.

---

## 4. Ratings (D10, evolving)

The starting set is built from v1's 20 attributes, plus these candidates:

| Candidate | Purpose |
|---|---|
| **STRENGTH** (replaces POWER, used by every role) | Bull rush, anchoring, breaking tackles, boxing out, press release, stiff-arms |
| **AGILITY** | Jukes and spins, mirroring in coverage and pass protection |
| **CATCHING** (replaces CATCHRADIUS) | 3D catch radius plus reliable hands |
| **BALLSECURITY** (or folded into STRENGTH) | Fumbles |
| **KICKPOWER, KICKACCURACY** | K and P |
| **STAMINA** | Fatigue drain and recovery |
| **DURABILITY** | Injury risk |

- Each attribute is defined in one table: its interpolation to settings, its ideal value (for grades), and its per-position default and spread for generation.
- OVR weights live in data.
- Guardrail: each role's OVR stays a small, readable set.

**The current set** (`league::ratings`), 84 attributes, each 0–1. The first 26 came with Phase 6. The other 58 each replace a sim constant that used to be the same for every player (see "Ratings expansion" below).

| Group | Attribute | What it does | Sim setting |
|---|---|---|---|
| Physical | **SPD** Speed | Top speed. | speed 7.0–10.6 yd/s |
| Physical | **ACC** Acceleration | How fast he gets to top speed. | accel 5.4–9.4 yd/s² |
| Physical | **AGI** Agility | How sharply he changes direction. | cut: accel × 1.25–1.75 |
| Physical | **STR** Strength | Force in contact and in blocks. | strength 0.8–1.2 (force) |
| Physical | **JMP** Jumping | How high he gets for a ball. | leap 2.4–4.4 yd/s |
| Physical | **STA** Stamina | How slowly he tires during a game. | drain 1.4–0.6 |
| Physical | **DUR** Durability | How rarely he gets hurt. | fragility 1.6–0.4 |
| Physical | **RCV** Recovery | Getting his wind back on the sideline and at breaks. | recovery ×1 ±40% |
| Physical | **TGH** Toughness | How fast he comes back from an injury. | severity ×1 ∓40% |
| Passing | **THP** Throw power | Fastest throw: distance and zip. | arm 18–32 yd/s |
| Passing | **THA** Throw accuracy | How close his throws land to the aim point. | accuracy 0.06–0.01 rad |
| Passing | **QKR** Quick release | Time from deciding to throw to the ball leaving his hand. | throw_motion 0.25 s ∓40% |
| Passing | **PKT** Pocket presence | How early he feels pressure and moves in the pocket. | feel 1.6 s ±35% |
| Passing | **BLD** Blind-side feel | How late a rusher from his blind side registers. | blind 0.6 s ∓60% |
| Passing | **ANT** Anticipation | How early he throws before a route comes open. | anticipate 0.2 s ±75% |
| Passing | **PRO** Processing | How fast he gets off a covered receiver and on to his next read. | read_time 0.5 s ∓40% |
| Passing | **GUN** Gunslinger (style) | How tight a window he'll throw into, deep most of all. | open_bar 1.5 yd ∓40%; deep_need 0.06 ∓60% |
| Passing | **CMP** Composure | How close a rusher gets before he panics and throws. | panic 0.35 s ∓40% |
| Passing | **IMP** Improvisation | How long he extends a play out of the pocket. | extend 2.0 s ±50% |
| Passing | **PPT** Pocket patience (style) | How long he'll hold the ball before getting rid of it. | late 4.0 s ±25% |
| Passing | **TOR** Throw on the run | Accuracy while moving. | on_the_move 0.05 ∓60% |
| Passing | **TUP** Throw under pressure | Accuracy with a rusher in his face. | poise ×1 ∓50% |
| Passing | **DAC** Deep accuracy | Accuracy on throws past 10 yards, fully at 30. | deep_spread ×1 ∓40% |
| Passing | **TCH** Touch | Getting the distance right: fewer balls long or short. | touch 0.7 ∓50% |
| Passing | **SCR** Scramble (style) | How readily he takes off when the pocket breaks down. | scramble: 0.55 × SPD × 2 × SCR |
| Passing | **ESC** Escape outside (style) | Where he goes when he leaves the pocket: high for the sideline, low up the middle. | escape: −1 to 1 |
| Receiving | **CTH** Catching | Securing a ball that reaches his hands. | hands: drops × 1.7–0.3 of the position base |
| Receiving | **RTE** Route running | How sharply he breaks at speed. | route |
| Receiving | **RLS** Release | Beating a press jam. | release: ±0.25 off the jam odds |
| Receiving | **SPC** Spectacular catch | Fingertip, diving and leaping catches. | fingertips 0.75 ±25%; diving 0.55 ±40%; leaping 0.9 ±10% |
| Receiving | **CIT** Catch in traffic | Catching with a defender's hands there; securing it fast. | traffic 0.72 ±30%; secure 0.3 s ∓40% |
| Receiving | **SFT** Soft hands | Holding on to fastballs. | fast_penalty 0.02 ∓70% |
| Receiving | **BTR** Ball tracking | How early he turns to play the ball in the air. | track 0.45 s ±50% |
| Receiving | **CIS** Catch in stride | Speed kept through a catch. | stride 0.92 ±6% |
| Ball carrying | **VIS** Vision | Seeing running lanes and what a tackler will do. | vision |
| Ball carrying | **ELU** Elusiveness | How often he tries a move instead of running through contact. | flair 0.1–0.9 |
| Ball carrying | **BSC** Ball security | Holding on through contact. | ball_security |
| Ball carrying | **JKM** Juke move | How well his juke works (and how often he picks it). | juke |
| Ball carrying | **SPM** Spin move | How well his spin works, once he has it. | spin, once unlocked |
| Ball carrying | **SFA** Stiff arm | How well his stiff arm works. | stiff_arm |
| Ball carrying | **TRK** Trucking | Running over a tackler; leg drive in a pile. | truck |
| Ball carrying | **HRD** Hurdle | How well his hurdle works, once he has it. | hurdle, once unlocked |
| Ball carrying | **PAT** Patience (style) | How much he slows to wait for a lane. | throttle 0.8 ∓15% |
| Ball carrying | **LGD** Leg drive | Driving forward while wrapped up. | leg_drive 3.0 yd/s ±40% |
| Ball carrying | **FFW** Falls forward | Yards gained falling as he's tackled. | fall_lean 1.4 yd/s ±50% |
| Blocking | **PBK** Pass blocking | Set, punch and mirror in pass protection. | pass_block |
| Blocking | **RBK** Run blocking | Winning and sustaining a run block. | run_block |
| Blocking | **BPU** Blitz pickup | A back's range picking up blitzers, and his chip. | pickup 4.0 yd ±40%; chip 0.35 ±50% |
| Blocking | **PNC** Punch | How far his first punch sets a rusher back. | punch 0.5 ±40% |
| Blocking | **ANC** Anchor | Giving ground slowly to a rusher. | anchor 1.0 yd/s ∓50% |
| Blocking | **FTW** Footwork | Mirroring where a rusher is going. | mirror_lead 0.25 s ±60% |
| Blocking | **PPA** Protection awareness | How far he looks to help when nobody comes. | help_range 3.0 yd ±40% |
| Blocking | **RBP** Drive blocking | Moving a defender he's beating. | drive 1.6 yd/s ±40% |
| Blocking | **GOF** Get-off | Firing off the ball on a run. | fire 0.8 yd/s ±50% |
| Blocking | **LBK** Blocking in space | Taking an angle on a moving defender. | lead 0.6 s ±50% |
| Pass rush and run defense | **PMV** Power moves | Bull rush. | power |
| Pass rush and run defense | **FMV** Finesse moves | Speed rush, rip, swim, spin. | finesse |
| Pass rush and run defense | **BSH** Block shedding | Getting off a run block. | shed |
| Pass rush and run defense | **BND** Bend | Working around a blocker once he's winning. | bend 2.5 yd/s ±40% |
| Pass rush and run defense | **RPL** Rush plan | How soon he goes to his counter when a move stalls. | counter 0.2 ∓60% |
| Pass rush and run defense | **DTA** Double-team anchor | Still winning against two blockers. | double 0.35 ±50% |
| Pass rush and run defense | **HLD** Hold the point | Fighting back to his spot in a run block. | hold 0.6 yd/s ±50% |
| Pass rush and run defense | **BAT** Batting passes | Getting his hands up at the throw. | bat ×1 ±80% |
| Coverage | **BRK** Break on ball (was AWR) | How fast a defender reacts to a throw and breaks on it. | reaction × 1.6–0.4 of the position base |
| Coverage | **MCV** Man coverage | How closely he mirrors his man. | mirror × 1.6–0.4 |
| Coverage | **ZCV** Zone coverage | Closing on the receiver in his zone. | squeeze 0.75 ±25% |
| Coverage | **DSC** Discipline | Not biting on the QB's eyes or a draw. | eyes ×1 ∓60%; draw_read 2.0 ∓50% |
| Coverage | **PRS** Press | Winning a jam at the line. | jam 0.45 ±40% |
| Coverage | **CLS** Closing | Making up ground on his man in man coverage. | close 2.5/s ±40% |
| Coverage | **BSK** Ball skills | Catching what he gets his hands on, even over his shoulder. | pick 0.6 ±40%; over_shoulder 0.45 ±50% |
| Tackling and pursuit | **TAK** Tackling | Wrapping up and finishing. | tackle |
| Tackling and pursuit | **HIT** Hit power | Going for the big hit: knocks the ball loose, misses more. | hit |
| Tackling and pursuit | **PRC** Play recognition | How fast he reads run. | diagnose × 1.6–0.4 |
| Tackling and pursuit | **PUR** Pursuit | Taking a cut-off angle on a ball carrier. | pursuit 2.0 s ±50% |
| Tackling and pursuit | **STP** Strip | Punching the ball out at the catch and in a tackle. | strip ×1 ±80% |
| Tackling and pursuit | **DVR** Diving reach | How far a diving tackle reaches. | dive_reach 0.6 yd ±60% |
| Tackling and pursuit | **MTR** Motor | How fast he's back in the play after a miss. | retry 0.8 s ∓50% |
| Tackling and pursuit | **SHT** Shed tackle | Grabbing a runner while still blocked. | engaged_grab 0.15 ±60% |
| Special teams | **KPW** Kick power | Fastest kick: distance. | kick_power 18–34 yd/s |
| Special teams | **KAC** Kick accuracy | How straight his kicks fly. | kick_accuracy 0.10–0.01 rad |
| Special teams | **LSN** Long snapping | Speed of his snaps on punts and kicks. | long_snap 20 yd/s ±25% |
| Special teams | **HNG** Hang time | How long his punts hang. Nothing on kickoffs. | kick_hang ±0.4 s; punt_loft ±0.06 rad |
| Special teams | **PIN** Coffin corner | Dropping a short punt near the goal line with backspin. | pin ∓4 yd |
| Special teams | **FLD** Fielding | A returner's hands: fewer muffs. | muff ×1 ∓60% |
| Special teams | **RTA** Return aggression (style) | How rarely he fair-catches. | fair_catch 2.0 s ∓50% |

How to read the setting column:
- A range (`7.0–10.6`) is the value at a rating of 0 and at 1.
- The rest sit **around the old constant**: a rating of 0.5 gives exactly that constant (a test checks this to the bit), and the setting moves by the percentage at 1 and at 0. ± means a higher rating raises the value; ∓ means it lowers it (for times and odds where less is better). "×1" is a plain multiplier.
- The spreads are first guesses, untuned (Phase 8).
- Six are styles, best in the middle (ideal 0.5): GUN, PPT, SCR, ESC, PAT and RTA. Either end plays differently rather than worse.

- Most attributes map onto the same sim setting line for every position (a fast lineman runs as fast as a fast receiver).
- CTH, BRK, MCV and PRC are rated against the player's position: 0.5 is the position's average, because their sensible ranges differ by position (a safety's hands and a receiver's are different scales).
- Generation means reproduce the placeholder profiles the sim was tuned on (a test checks this).
- Ideals: 1, except ELU 0.9 and HIT 0.8 (a runner who always tries moves, or a hitter who always goes for the big one, is worse).
- Move unlocks: the spin (SPM ≥ 0.55) and the hurdle (HRD ≥ 0.35 and JMP ≥ 0.65).
- Body: height and weight per player. Weight is the sim's mass; height sets reach and catch height.

---

## 5. Simulation systems

### 5.1 Physics
- Players have mass, an acceleration limit and a top speed, and collide by mass.
- The ball moves in 3D under gravity.
- **On the ground** it bounces and rolls; a football's odd shape is modeled as randomness in each bounce.
- Sidelines and the end zone are checked in 3D: toes in bounds, the ball breaking the plane.

### 5.2 Personnel, formations and assignments
- Data:
  - Offensive personnel: 11, 12, 21, 22, 10.
  - Formations per personnel group.
  - Route concepts, run concepts, protections.
  - Defensive fronts: 4-3, 4-2-5, 4-1-6.
  - Coverage structures.
- The defense substitutes by personnel and situation.
- Assignments resolve against the actual alignment, so players match up by position on the field, not by label.

### 5.3 Ball in the air
- **The QB's read:** concept-based progressions, sampled at 10 Hz.
- **Trajectory choice:** bullet, touch or lob, solved to reach catch height at the predicted spot while clearing underneath defenders.
- **THROWPOWER** limits which trajectories are possible.
- **Accuracy perturbs the launch velocity**, so misses come out as high, behind or short.
- **Tracking the ball:** players start tracking after a rating-based reaction delay.
- **Fighting for position:** players pick catch points on the arc and box out.
- **The catch:**
  - Whoever's 3D reach meets the ball first touches it first.
  - Possible results: catch, drop or tip. Tipped balls stay live.
  - A punch-out check when a defender's hand is in the window.
  - A big hit at the catch can knock it loose.
  - Toes must land in bounds.

### 5.4 Trenches and run game
- **Engagements** track leverage, depth toward the QB, balance and hand control.
- **Rusher moves:** speed rush and dip, bull rush, swim/rip/club, spin, stunts. The rusher counters when the first move stalls.
- **Slide protection:** a free pass blocker helps on the most dangerous rusher near him (the most rush skill over his blocker's pass blocking), so a great rusher draws the double team.
- **Blocker skills:** set depth, punch timing, anchor, mirroring. Doubles and chips are explicit assignments.
- **A win** means the rusher gets past the blocker's hip, with no teleporting.
- **Pocket collapse** drives the QB to step up, drift, lose accuracy or scramble.
- **Run concepts** (inside zone, outside zone, power, counter, draw) each have a designed gap. Engagements decide gap control. RB VISION (best below 100) reads press, cutback or bounce. Linebackers fill or flow.

### 5.5 Open field
- **Duel trigger:** a defender within ~2.5 yards and closing.
- **Carrier options:** juke, spin, stiff-arm, truck, hurdle, stop-start, protect the ball.
- **Defender options:** break down, wrap up, big hit, dive at the legs, push out of bounds.
- **Resolution:** a rock-paper-scissors table weighted by ratings and geometry.
- **Momentum:** mass × velocity sets yards after contact and how gang tackles play out.
- **Fumbles** come from duel outcomes (hits, ball security, fatigue). Loose balls bounce and roll into recovery scrums.

### 5.6 Game flow
- **Clock:** 4 × 15 minutes, play clock runoff, timeouts, two-minute warning, NFL overtime.
- **Special teams** use the same physics:
  - Field goals and extra points: KICKPOWER and KICKACCURACY; blocks.
  - Punts: hang time, bounce and roll, downed or out of bounds, muffs.
  - Kickoffs: touchbacks and returns; onside kicks.
- **Returns** use the open-field systems. Units come from the depth chart.
- **Stamina and injuries** arrived in Phase 6 (`sim::wear`). They're on in league games and off in exhibition games.
- **Stamina** drains per snap with effort and recovers between plays and on the sideline. It scales effective physical ratings, and rotation follows the depth chart.
- **Injuries** (light, toggle): the risk per collision comes from impact energy, position, fatigue and DURABILITY. The next player on the depth chart steps in.

### 5.7 Play calling
- **Smart mode:**
  - Situation: down, distance, field zone, score, time.
  - Memory within the game: success rate by concept against each coverage family, by receiver against each defender, and by run gap against each front.
  - Calls picked by weighted chance, starting from the team's tendency sliders.
  - Counters: shadow or bracket a hot receiver; answer the blitz; run against two deep safeties.
  - Player-level memory: cushion after getting beaten; which rush counter worked.
- **4th down and 2-point tries:** options compared using an expected-points table generated by the harness, with a team aggressiveness slider.
- **Coach mode:** 3 Smart calls for your side. The first, preselected, is the call Smart itself would make, so always accepting it plays like the AI (`harness coach`).
- **Tendency** and **Uniform** modes for testing.

---

## 6. League layer

**Run flow:**
1. Generate the league (teams, O6).
2. Generate the base rosters (O5).
3. Snake draft.
4. Set the depth chart.
5. 14 weeks of games with training.
6. Playoffs.
7. Season recap.

**Base rosters:** each team's total strength is equal, but its strong and weak position groups are random.

**Draft:**
- About 140 prospects, with per-position caps.
- CPU value = how much a prospect beats its current starter (or fills a depth need) + pool urgency + a strategy profile (v1's best-available, positional and value strategies are good starting points).

**Training (each week):**
- A 3-point focus budget, with shrinking returns and a weekly cap per attribute.
- **Game plan:** one of the three focus points traded for the install that pays most against the opponent's tendencies (from a scouting report), for that game. The install is picked automatically, since the biggest bonus always wins; the choice is growth against a better Sunday.
- **Practice intensity:** growth in exchange for fatigue and injury risk.
- **Move unlocks** at grade thresholds.
- CPU teams train automatically.

**Stats:** box scores, season stats, advanced stats, awards, and percentiles against the generated player distribution.

**Saves:** IndexedDB, versioned.

---

## 7. Rendering and camera

- **Three.js scene:** a field, stylized tokens with numbers, ball shadows and heights, and jumps.
- **The camera is renderer-only:** a camera director works from interpolated snapshots and events, never touching the sim's random numbers.
- **Modes:**
  - All-22 (overhead orthographic).
  - Broadcast (high sideline, follows the play).
  - Game (low behind the offense, which attacks up the screen; follows the ball; default).
  - Behind-QB, end zone and catch-point close-up (mostly replays).
- **Director behavior:**
  - Frame the formation before the snap.
  - Keep the QB and the deepest receiver in frame during the dropback.
  - Pan ahead to the catch point on a throw.
  - Follow the carrier with a lead.
- **Smoothing:** springs that settle without overshooting.
- **Replays** are re-simulated, so the director can plan shots knowing the whole play, and any replay can be rewatched from any angle.
- **Readability:** an All-22 minimap, screen-space labels, debug overlays as ground decals.
- **Phone:** modest geometry, a capped pixel ratio, touch controls for camera mode and the coach-mode picker.

---

## 8. Measurement harness

- A native CLI that runs N games or seasons with random leagues and any play-call mode, then reports metrics.
- It also generates the expected-points table.
- It reports from Phase 1 onward. Since Phase 8, `harness bands` enforces the bands in CI on league seasons (8 runs, seed 1).
- Rough target bands (approximately modern NFL):

| Metric | Band |
|---|---|
| Completion % | 62–67 |
| Yards per pass attempt | 6.5–7.5 |
| Yards per carry | 4.0–4.6 |
| Sack rate | 6–8% |
| INT rate | 2–3% |
| Points per team per game | 20–25 |
| 3rd-down conversion | 37–43% |

---

## 9. Phases

| Phase | Scope | Exit criteria |
|---|---|---|
| **0. Tooling & scaffold** | Linker (O1); repo + license + Pages deploy (O2); Cargo workspace + Vite/Svelte app; wasm build integrated; CI (fmt, clippy, tests, wasm build, deploy); a sim that steps empty, plus a debug viewer | Push to main deploys a page that loads the WASM module and renders a field |
| **1. Sim foundation** | Physics + 3D ball (air and ground); seeded random numbers; personnel/formation data; basic agents (routes, coverage, pursuit, blocking placeholders); events; harness skeleton; All-22 debug viewer with overlays | Deterministic 11-a-side plays run headless and watched; harness reports basic metrics |
| **2. Passing game** | Concepts and progressions, trajectory solver, 3D catch contests, coverage structures and matchups, QB pocket movement | Passing plays look and measure plausibly; catch contests visibly varied |
| **3. Trenches & run game** | Engagement model, rush moves, protections, run concepts, gap control, scrambles | Pressure and run game plausible; pass-rush win rate measured |
| **4. Open field & loose balls** | Ball-carrier duels, tackling, yards after contact, fumbles, recovery scrums | Duels visible in replays; yards after contact and fumble rate measured |
| **5. Game flow & play calling** | Clock, downs, OT, special teams, Smart/Tendency/Uniform modes, expected-points table, decision-point API | Full games simulate headless; ~50 ms per game target checked |
| **6. League** | Ratings/OVR/grades, team generation, base rosters, draft + CPU logic, depth chart, schedule + playoffs, training, stamina/injury bookkeeping, stats/awards/percentiles, saves | A full run (draft → champion) works through the API and the harness |
| **7. UI & presentation** | Svelte screens in the Q1 styles (tabletop cards for draft and rosters, film room for play calling and depth chart, broadcast package in game); broadcast camera + replays; the four watch modes (Q2) + highlight reel; audio (Q4, R1); phone check | A full season playable in the browser, under 2 hours (P2) |
| **8. Realism & balance** | Enforce harness bands; tune draft difficulty and how much OVR predicts winning; balance coach mode against the AI | Bands enforced in CI; playtest sign-off |

**Status:** Phase 0 done. Phase 1 done: real 11-on-11 plays (10 formations across 5 personnel groups, 8 pass concepts, 4 run concepts, 3 defensive packages, Cover 0–4) with defensive alignment and assignments read from the offense's actual alignment; a scrimmage loop with downs; events and play results; harness `plays` metrics (~150 µs per play natively, ~19 ms per 130-play game); All-22 overlays. The Phase 1 agents are deliberate placeholders, each named in the module headers with the phase that replaces it. First metrics (Uniform calls, untuned): 46% completions, 7.1 Y/A, 7% INT, 4% sacks, 3.8 YPC with ~50% of runs stuffed. The run game is the weakest area, which Phase 3 owns.

Phase 2 done (passing game).
- **Skills.** Placeholder technique skills in real units (arm, accuracy, hands, reach, height, leap, reaction, mirror, route) sit beside the physical profile. Phase 6 derives both from ratings.
- **The QB.** A timed progression with an openness bar that drops as the play ages or he is pressured, plus a hot read. He moves in the pocket away from his estimated time to be hit, with a blind side he perceives late. A 0.25 s throwing motion re-plans at release, and he throws away when nothing is open.
- **The throw.** The trajectory solver picks the speed and loft that lead the receiver along his predicted path, within the passer's arm, while scoring how well underneath and trailing defenders threaten the lane. The prediction runs the receiver's route with the same goals and movement model the play uses, so it matches how he really rounds each break. Receivers follow each route leg as a line, so a rounded break comes back onto the route. Accuracy perturbs the release; each miss is labeled (high, behind, wide, and so on).
- **The catch.** A per-tick 3D first-touch sweep over hand zones, at the ball's closest approach. Catch odds depend on fingertips, diving, leaping, ball speed, a rival's hands and the defender's angle. Outcomes include drops, fingertip and tipped balls (tips stay live), breakups, punch-outs, a securing window (big hits can knock the ball loose) and feet in bounds. Jumps are ballistic.
- **Coverage.** Lagged man mirroring with inside leverage, press jams, zones with eyes, and two new shells (Cover 2 Man, Cover 6). Deep zones have landmarks at 15–18 yd. Deep defenders bail there at a backpedal and carry vertical threats with a cushion that grows with the receiver's speed.
- **Concepts.** In and Cross routes and four new concepts (12 in all).
- **Harness.** It reports catch-contest shares, separation (overall and by coverage), placement and trajectory mix. It also reports results by throw depth (completion, the receiver's failure rate on balls he touched, distance from the aim) and by the target's route against man and zone. The new `trace` command follows one play's target every 0.1 s, with his route's waypoints.
- **Metrics** (20,000 Uniform plays):
  - 64.2% completions, 2.3% INT, aDOT 9.3, 2.1 s to throw.
  - Completion by depth: 76% under 10 yd, 68% at 10–20, 39% at 20+.
  - First touches on targets: catch 66%, breakup 13%, drop 3%, fingertips 5%, tipped 4%, untouched 6%, INT 2%.
  - Separation at the catch is 3.8 yd (3.4 against Cover 1, 4.3 against Cover 3).
  - About 280 µs per play, ~37 ms per 130-play game. Predicting receivers' paths is the main cost.
- **Known gaps.**
  - Y/A is 14.8 because YAC is 14 yd per catch. Phase 1 already had 10.8, from tackling that Phase 4 replaces. TDs are 14% of plays for the same reason.
  - Runs gain 5.0 YPC with 21% going 10+. Deeper safeties leave more room behind the second level (Cover 3 is worst), which Phases 3–4 (run fits, tackling) must absorb.
  - Sacks are 1.1%, because pressure is Phase 3.
  - Players don't box out for position yet.
  - Contested catches are rare (3% of catches).

Phase 3 done (trenches and run game).
- **Trench skills.** Placeholder trench skills (power, finesse, pass block, run block, shed, vision, diagnose, scramble) sit beside the Phase 2 skills.
- **Blocks are contests** (`trench`). Each rep (10 Hz) moves the defender's `edge` by his move's skill against the blocker's, a physical edge (acceleration, cut, force), and noise. At 1 he is past the blocker's hip, which his path has been working him toward all along, so nothing teleports. The blocker's punch sets the start.
- **Pass rush.** Rushers use speed rush, bull rush, rip, swim and spin. Each starts with the move that suits his build and alignment and switches to a counter when it stalls. Every engaged rusher pushes the pocket back, a bull rusher faster. Blockers set at depth, mirror, absorb, and give up a shoulder as they lose.
- **Protection.** Free linemen double, and backs on a Check route pick up a free rusher or chip on the way out. Four-man fronts run an end–tackle stunt some of the time. A beaten blocker rarely recovers.
- **Run game** (`run_game`). Gaps come from the actual line. Inside and Outside Zone step play side and climb, Power pulls the back-side guard with a fullback or tight end kicking out, and Counter pulls guard and tackle. The draw pass-sets, rides the rush upfield and fools the line for a while. Front defenders own gaps (closest-first, plus-ones, contain on the outermost) and fill or flow; the secondary comes up after its read. Run blockers fire off the ball and drive defenders when they win; defenders shed faster near the ball. The back scores lanes with vision error and a scheme-set pull toward the design.
- **Tackling placeholder** (Phase 4 replaces it). A defender his blocker controls can't reach the runner, and grabs and broken tackles cost the runner speed. A tackled runner falls with the pile's momentum.
- **QB.** He scrambles when pressured with clear ground ahead, and still looks to throw until he nears the line.
- **Harness.** It reports pass-rush win rate per rusher (within 2.5 s), pass-block win rate per dropback, pressure and time to pressure, sacks per pressure, scrambles, rush wins by move, the run-yardage distribution, run tacklers by position, and each concept's YPC, stuffs, 10+ and yards before contact. A new `field` command prints all 22 players' spots, jobs and block states through a play.
- **Metrics** (20,000 Uniform plays):
  - Pass rush: 11.9% win rate per rusher, 57.5% pass-block win rate, pressure on 24.5% of dropbacks (at 2.2 s), 5.9% sacks (24% of pressures), 5.3% scrambles.
  - Runs: 4.2 YPC, 15% stuffed, 11.6% going 10+. By concept: Inside Zone 4.4, Outside Zone 4.8, Power 4.2, Counter 3.8, Draw 3.6 YPC.
  - Run tackles: DL 29%, LB 29%, CB 25%, S 17%.
  - About 340 µs per play, ~45 ms per 130-play game.
- **Known gaps.**
  - Run yardage bunches at 0–2 yd (41%), with 3–5 yd at only 19%. Tackling is still the Phase 1 chance-on-contact, and Phase 4's duels should spread it.
  - Draws are stuffed 33% of the time: rushers still meet the back behind the line (yards before contact −2.3).
  - Y/A is 10.8 and YAC is 9 yd per catch, both from the Phase 1 tackle placeholder (Phase 4).
  - Time to throw is 2.1 s, short of the NFL's ~2.7.
  - Pressure counts only an unblocked defender within 2.5 yd, which is stricter than charted pressure (hurries).
  - Bull rush wins are a third of all wins, with spins and swims rare.

Phase 3 follow-up (after the first playtest).
- **Edge rush.** Ends lined up outside the tackles rush the arc (`trench::rush_aim`) instead of steering straight at the QB, so they win and lose one-on-one outside rather than piling into the middle. Ends and tackles now win about equally often (0.33 and 0.32 wins per dropback); before, ends won a third as often as tackles. A defender who slips contact while winning (`ESCAPE`) has beaten the block; otherwise a broken contest resumes if the pair meet again within `RESUME`.
- **Run blocks move people.** A player braking is stronger than one pushing, so contact alone never moved a defender off his spot. Now whoever is losing a run block gives ground (`trench::give_ground`, `YIELD` × the winner's advantage): blockers drive defenders off the ball, and winning defenders penetrate. Climbing blockers lead their man (`LEAD_CAP`) instead of running past him, and push from where they have hold of him.
- **Outside zone** aims `WIDE_AIM` outside the D gap at the line, from a wider mesh (`WIDE_MESH`), so the back's track runs flat before he turns up.
- **Scrambles** are the passer's skill × `SCRAMBLE_ODDS` per decision.
- **Game camera** (default): low behind the offense, attacking up the screen.
- **Metrics** (20,000 Uniform plays):
  - Pass rush: 14.2% win rate per rusher, 51.6% pass-block win rate, pressure on 20.8% of dropbacks, 4.5% sacks, 2.9% scrambles.
  - Runs: 4.6 YPC, 18% stuffed, 13.5% going 10+, run-block win rate 68%. By concept: Inside Zone 4.6, Outside Zone 5.0, Power 4.9, Counter 4.6, Draw 4.0 YPC.
- **Known gaps.**
  - Wins rarely become sacks (22% of pressures): the passer gets the ball out at 2.1 s.
  - Draws are boom or bust: 41% stuffed, 15% going 10+.
  - Streaks get open too often, likely from personnel mismatches (a linebacker on a tight end); not yet looked at.

Phase 4 done (open field and loose balls).
- **Open-field skills.** Placeholder skills for the five carrier moves (juke, spin, stiff-arm, truck, hurdle), `flair` (how often he tries one), `ball_security`, and defensive `tackle` and `hit`.
- **Duels** (`duel`). Inside `DUEL_RANGE` a defender commits to a technique (break down, wrap up, big hit, dive, push out) and the carrier to a move (or none: run through, or protect the ball). Choices weigh skills and geometry: closing speed, angle, the sideline, and a carrier caught from behind. A carrier with vision may read the technique and favor its counter. At contact an RPS table (`edge`) plus move skill against tackle skill plus momentum (mass × speed, with a cap so light backs still matter) sets the escape odds on a logistic curve. Escapes play out as moves: a juke sidesteps, a stiff-arm or truck shoves the tackler away, a hurdle leaves the ground, and a fooled tackler is stunned for a while.
- **Wraps and gang tackles.** A failed escape is a wrap, not an instant whistle. The carrier keeps driving (`WRAP_DRIVE`) for yards after contact, teammates join the pile, and each 10 Hz decision rolls for him going down or breaking free. Blocked defenders can only grab, weakly.
- **Who tries moves, and who makes them.** Flair sets how often a carrier tries a move rather than running through; each move's skill sets how often he picks it and how often it works. In the harness, low-, mid- and high-flair carriers try moves on 27%, 53% and 63% of duels, and moves succeed 21%, 27% and 34% of the time across the low, mid and high skill tiers.
- **Fumbles and scrums.** Each hit can strip the ball, more from a big hit or from behind, less when he protects it, and much more for a passer hit in his windup (strip sacks). The ball bounces loose; players within `LOOSE_RANGE` go for it and the rest pursue. Recovery is a scrum weighted by closeness, hands and mass. A recoverer in the clear scoops and runs, otherwise he falls on it. Out of bounds stays with the fumbling team. Lost fumbles end the drive, and defensive TDs count.
- **Pursuit** leads the carrier (an intercept capped at `PURSUIT_HORIZON`), and break-down tacklers slow to gather.
- **Viewer.** The feed narrates duels, fumbles and recoveries, and a callout (JUKE, SPIN, BIG HIT, FUMBLE) floats over the carrier.
- **Harness.** Squads now come from a pool of 32, drawn per play, so one pairing's matchups don't skew a run. It reports duels and missed tackles per play, duel results, yards before and after contact (runs and catches), the YAC distribution, fumbles and strip sacks, and an escape matrix of move × technique. Balance tables show yards per play and success rate for pass concepts × coverage, routes × coverage, and run concepts × coverage and × front, with each row's best and worst matchup.
- **Metrics** (40,000 plays, squad pool):
  - Passing: 66.9% completions, Y/A 11.4, 2.4% INT, 2.8% sacks, 2.1 s to throw, YAC 7.9.
  - Runs: 4.1 YPC, 17% stuffed, 8.6% going 10+, run-block win rate 75%. Runs gain 0.4 yd before contact and 3.6 after.
  - Open field: 0.80 duels and 0.17 missed tackles per play (NFL ~0.17); 19% of duels escaped; 22% of tackles had help.
  - Fumbles: 1.5% of touches, 54% lost, strip sacks 8.7% of sacks.
  - Balance: pass concepts range from 6.3 (Quick Outs) to 15.5 (Dagger) yd per play. Most have a clear best and worst shell: Four Verticals beats Cover 2 Man and stalls against Cover 6, Smash beats Cover 1, and Curl-Flat struggles against Cover 4. Runs other than the draw sit between 4.3 and 4.7 YPC, and all do worst against Cover 3 or 4.
  - About 290 µs per play, ~38 ms per 130-play game.
- **Known gaps.**
  - YAC is heavy-tailed (25% of catches go 10+ after the catch) because receivers are often wide open (separation at the catch 3.8 yd, 25% at 5+). Slants and seams gain 18–20 yd per target. This is a coverage problem (Phase 2) and ties to the streaks note above.
  - Draws gain 2.7 YPC and are stuffed 45% of the time, worst against man coverage.
  - Sacks are 2.8% of dropbacks (NFL ~6.5%) with time to throw at 2.1 s.

Phase 4 follow-up (after the first playtest).
- **Visible duels.** A move that works plays out as a short burst the movement model doesn't steer (`Play::burst`): a juke cuts about 1.5 yd sideways, a spin swings around the tackler, a beaten tackler lunges past, and a stiff-arm or truck drives him back and puts him on the ground. Players off their feet show flat in the viewer (`FLAG_DOWN`).
- **Falling forward.** A tackle is a fall, not a whistle: carrier and tackler go down over `FALL_TIME` with their combined momentum, and a runner still driving leans forward (`FALL_LEAN`). The ball is spotted where he lands. A big hit's momentum drives him back instead.
- **Big hits come from momentum.** A defender picks one in proportion to the square of his impact (mass × closing speed), twice as often on a receiver still securing the catch. Its force in the duel and on the ball is that impact. Big hits fell from 17% to 6% of techniques.
- **Catching costs speed.** A receiver keeps 92% of his speed on a ball in stride, less for a ball behind him, off his body or in traffic. YAC fell from 7.9 to 5.0 per catch.
- **Man coverage.** A man defender's cushion used to shrink on a clock, so off corners stepped up and stood while the receiver ran by. Now the cushion shrinks as the receiver runs (`CLOSE_RATE`), the corner turns over its last `TURN` yards, and he runs at the receiver's velocity as he sees it, corrected toward his spot (`CATCH_UP`). On go routes against man, receivers led by 1+ yd at 2.5 s in every rep before and in about half now.
- **Deep balls.** The target tracks the ball for the last half of a long flight (`TRACK_SHARE`), so he can adjust to an off-target deep throw.
- **Runners.** A back throttles back to `PATIENCE` of his speed when his lane is closing, so he can cut, and runs flat out into daylight. The designed hole pulls him only while it's open (`DESIGN_OPEN`), so a filled hole (an end sitting in the outside zone's aiming point) sends him elsewhere.
- **Stalk blocks.** Receivers and backs blocking in space set up between their man and the ball and mirror him, with a pass-set's reach, instead of charging at him.
- **Edge rush.** Ends are now built lighter and quicker, with more finesse, and tackles heavier and stronger. An end who has beaten his man bends straight at the QB instead of resuming the arc. The QB's blind side is now everything beyond 90° from where he's looking. Ends went from 19% to 43% of pressures and from 16% to 45% of sacks.
- **The pocket.** The QB climbs after his drop if the middle holds, shuffles away from closing rushers all the while (`drift`), slides or escapes wide when pressured, and gets `EXTEND` more seconds once he's out of the box. He is pickier on his first read (`OPEN_EARLY`).
- **Playbook.** Seven new pass concepts (Spacing, Snag, Mills, Sail, Comebacks, Post-Wheel, Scissors) and four new runs (Tight Zone, Mid Zone, Power Off-Tackle, Counter Inside), for 19 and 9.
- **Harness.** Yards after the catch by route (man and zone), runs' yards after contact by bin, and pressures and sacks by ends and tackles.
- **Metrics** (40,000 plays, squad pool):
  - Passing: 62.0% completions, Y/A 9.4, 2.5% INT, 4.0% sacks, 2.34 s to throw, YAC 5.0.
  - Runs: 4.1 YPC, 9% stuffed, 8.5% going 10+. Runs' yards after contact: 50% at 1–3 yd, 20% at 3–5.
  - Pass rush: 23.5% pressure, ends 43% of pressures and 45% of sacks.
  - Open field: 0.15 missed tackles per play; fumbles 1.7% of touches.
- **Known gaps.**
  - Y/A is 9.4: 32% of targets go 20+ yd (NFL ~12%), mostly from the new deep concepts. Play calling (Phase 5) should balance the mix.
  - Sacks are 4.0% of dropbacks (NFL ~6.5%), and strip sacks are 16% of them.
  - Runs are stuffed 9% of the time (NFL ~18%): the forward lean turns many stops into short gains.
  - Comebacks are rarely thrown (35 targets in 40,000 plays): the QB has moved on before they come back.
  - Seams against man complete 23%.

Phase 4 second follow-up (after the second playtest).
- **Real-width players.** The viewer draws each player as a puck about his width (from his weight: 18 inches for a 200 lb player, 22 for a lineman) instead of one twice that, kept short (`PUCK_HEIGHT`). The old puck was squashed to show a player on the ground, which read as sinking into the turf; now a downed player's puck tips over the way he fell (`DOWN_TILT`) and turns darker. (Jointed figures with limbs, and full-height cylinders, were tried and dropped.)
- **Bodies (`body`).** The sim tells the viewer each player's facing and pose; nothing in it moves anyone.
  - Facing: the QB squares up to his read; blockers, tacklers and men in a pile face their man; backpedaling defenders face the ball; everyone else faces where he's going.
  - Recorded poses: the moves that beat a tackler (juke, spin, stiff-arm, truck, hurdle), the beaten tackler's lunge, a big hit and falls.
  - Poses read each tick: a carrier setting up his move as the tackler closes, tacklers breaking down or diving, a pile, blocks, and the throwing motion.
  - The puck tips with them: it leans when running and into a block, a hit or a truck. It leans toward the tackler as he plants for a juke, then into the cut, and goes low on a dive. Callouts can be turned off (`Callouts`, `?callouts=0`), and `?skip=N&pause=1` opens on a given tick.
- **Jukes and spins.** They work more often (escapes: juke 27% → 34%, spin 27% → 31%), at the cost of plain run-throughs (11% → 9%), so missed tackles stay near the NFL rate (0.17 per play). A juke cuts 6.5 yd/s for 0.3 s and a spin swings for 0.45 s. A test checks that a carrier is carried well off his line by one (1.4 yd sideways in 0.3 s on average).
- **Deep throws need more room.** Past `DEEP_FROM` (20 yd), a throw needs `DEEP_NEED` more yards of openness per yard of length, since long throws miss by more (2.1 yd from the aim against 0.7 yd short). Targets 20+ yd downfield fell from 32% to 17%, and their completion rate rose from 36% to 38%. Go, seam and post targets fell by about 40%.
- **Blocking backs.** Stalk blocks are for receivers only; fullbacks and tight ends kicking out or leading attack their man again.
- **Playbook.** New routes: a hook (sit at 8 yd) and a back's angle route. Eight new short and intermediate concepts: Slant-Flat, Hank, Texas, Shallow Cross, Outs, Dig-Out, Double Ins, Curls. Snag now runs as drawn (#1 snag, #2 corner, #3 flat). Five new run schemes and six concepts: Trap, Duo, Iso and Lead Off-Tackle (lead block on the linebacker), Toss Sweep (pin and pull), Split Zone. That makes 27 pass concepts and 15 runs. Comebacks are read when the receiver comes back (2.7 s), not at his break.
- **Metrics** (40,000 plays, squad pool):
  - Passing: 68.4% completions, Y/A 8.4, 1.8% INT, 4.7% sacks, aDOT 7.8, YAC 4.4.
  - Runs: 4.0 YPC, 8.7% stuffed.
  - Concept spread: passes 4.7 (Shallow Cross) to 13.5 (Four Verticals) yd per play; runs 3.1 (Counter Inside) to 5.3 (Mid Zone, Lead Off-Tackle).
- **Known gaps.**
  - Backs get 35% of targets (NFL ~20%), and throws of 10–20 yd are 9% of targets (NFL ~25%). When the QB runs out of reads he throws to whoever is most open, which is usually the check-down. A read that comes open in a tight intermediate window rarely clears his bar.
  - Comebacks are still rare (24 targets): the flat defender sits in the lane to the sideline, and the throw solver counts any defender who can get there once the ball is out.
  - Completions are 68% (NFL ~65%) with the shorter mix; Y/A is 8.4 (NFL ~7).
  - Trap and Duo gain 3.3–3.4 YPC; Draw is still stuffed 30% of the time.

Phase 5 done (game flow and play calling).
- **Games** (`game`). Four 15-minute quarters with the play-clock runoff between snaps (normal, hurry-up, or milking a lead late), the two-minute warning, three timeouts a half, and the clock stopping for incompletions, scores, changes of possession and late out-of-bounds plays. Earlier in a half, out of bounds stops the clock only until the ready signal. Overtime follows the 2025 NFL rules: both teams get a possession, then sudden death. Regular-season games have one 10-minute period and can end tied; playoff games play on until someone wins. Every snap is a physical play on its own random stream, and calls and decisions draw from a separate one, so a play replays alone from its setup.
- **Clock management.** Teams kneel when that runs out the clock (counting the opponent's timeouts), spike in a drill with no timeouts left, try a field goal on the last snap of a half, and call timeouts in their two-minute drill or when trailing late on defense. 2-point tries follow the usual chart from late in the third quarter. Trailing teams kick onside late in the fourth.
- **Special teams** (`kicking`), with the same physics:
  - Kickoffs use the 2025 dynamic rules: the kick must land in the landing zone, and nobody else moves until it lands or is caught. Touchbacks come out to the 35 (or the 20 for a ball that landed in the field first), and kicks short of the zone to the 40.
  - Punts have hang time, a bounce and roll, fair catches, let-it-go decisions, gunners and a punt-return wall. Punts can be downed, go out of bounds or be muffed, and a punter near midfield pooches.
  - Field goals and extra points are ballistic through real uprights from kick power and accuracy, with blocks that go loose. `fg_chance` is the analytic make rate the calls use.
  - Return blockers pair off with cover men.
  - Placeholder skills `kick_power` and `kick_accuracy` cover KICKPOWER and KICKACCURACY. Kicking units come from the back of each depth chart until Phase 6 adds a special-teams one.
- **Play calling** (`calling`). Uniform, Tendency (the team's sliders) and Smart modes. Smart weighs down, distance, field zone, score and time, and keeps memory within the game: each concept's success against each coverage family, each run gap's success, the opponent's pass rate, and on defense what each coverage has allowed. It also counters: quick throws against pressure, runs against two-deep shells, and two-deep against a passing team.
- **Expected points** (`ep`, `ep_table`). `harness ep` measures what a 1st down is worth at each yard line (the next score in the half), conversion rates by yards to go, and the 2-point rate from simulated games, then rewrites the table. 4th downs compare going for it, punting and a field goal, plus the aggressiveness slider (default 0.2, a little more conservative than the table). There are late-game overrides: trailing late, a team kicks only if the field goal ties or wins, and in sudden death it kicks when in range.
- **Decision points.** A coached team's 4th downs, tries, late-half timeouts and, optionally, every play call (the top 3 Smart calls, the first recommended) stop the game until they're answered: `Game::decision` and `Game::answer`, and in WASM `pendingDecision`, `answer` and `setCoach`. `simulateGame(seed)` plays a game headless and returns its box score and play-by-play.
- **Viewer.** It plays a full game with a score bug and clock, players colored by team rather than side, kicks narrated in the feed, and a coach toggle with a decision panel.
- **Falling forward** is toned down: `FALL_LEAN` 1.8 → 1.4. That cost about 0.2 YPC.
- **Harness.** New commands: `games [n]` (the game-level bands, kicking, returns, clock use and ms per game), `game [seed]` (a play-by-play) and `ep [n]`. `determinism` also replays full games. CI runs `games 100` and times WASM games (`web/scripts/game-speed.mjs`).
- **Metrics** (1,000 Smart-vs-Smart games):
  - 27.8 points per team (band 20–25). 3rd downs converted 39.4% (37–43). 1.9 4th-down tries per team-game (NFL ~1.3), 64% converted. 5% of games go to overtime and 0.2% end tied.
  - Passing: 66.0% completions, Y/A 8.4, INT 2.1%, sacks 5.4%. Rushing: 3.5 YPC.
  - Kicking: FG 85%, XP 97%, 2-point tries 56%. Punts gross 47.3 and net 39.9. Kick returns average 20.4 with 21% touchbacks; punt returns average 13.3. Onside kicks recovered 6%.
  - Speed: about 60 ms per game natively and 72 ms in WASM, for about 165 snaps a game including kicks and tries. That misses the ~50 ms target: pass plays are 55% of the time.
- **Known gaps.**
  - Scoring is high because Y/A is 8.4 (band 6.5–7.5). YPC (3.5–3.8 across squad pools, band 4.0–4.6) and sacks (5.4%, band 6–8%) are low. Phase 8 tunes to the bands.
  - 2-point tries succeed 56% (NFL ~48%): offense near the goal line is strong.
  - Kick returns average 20 yd (NFL ~26).
  - There are no penalties, challenges or injury timeouts. Games have about 143 snaps from scrimmage, counting punts and field goals (NFL ~137).
  - Speed is over target (above).
  - Smart's memory has no receiver-vs-defender or player-level layer yet (shadowing a hot receiver, cushion after getting beaten, which rush counter worked).

Phase 5 follow-up (after the first playtest).
- **Coach-mode menus** are drawn from Smart's weights rather than being its fixed top three, so they change from snap to snap. They are also built to differ:
  - Offense: always at least one run and one pass, each from its own formation.
  - Defense: a pressure look (Cover 0 or 1, with the all-out blitz in at least `BLITZ_SHARE` of menus), a single-high zone and a two-high shell, each in its own package.
  - The call Smart weighs highest is listed first as the recommendation.
- **The toss is a toss.** The back runs flat for the sideline and the QB pitches the ball through the air to where he'll be (`TOSS_*` in `play`), with a `Pitch` event; a pitch that hits the ground is a loose ball. It used to be a handoff on the outside zone's track. The toss now gains 4.3 YPC with 8% stuffed (was 3.4 and 13%).

Phase 6 done (league).
- **Ratings** (§4): 26 attributes on straight lines onto the sim's settings (`league::ratings`).
  - OVR is a weighted closeness to ideal per position, scaled so the average starter is 60 (65 since the Phase 7 playtest) and one σ of starters is 10.
  - Letter grades come from the same closeness.
  - Players have a quality `q` (0 is an average starter); the attributes his OVR uses follow it.
- **League generation** (`league::team`):
  - 12 teams, each with a city, nickname, colors, play-calling tendencies, aggressiveness and draft strategy.
  - Base rosters of 35 (40 since round 4) with random strong and weak groups, leveled to equal strength (within about 1 OVR).
  - 140 prospects with an exponential quality tail, capped so no generational talent breaks the sim's contests.
- **Draft** (`league::draft`):
  - 9-round snake in a random order, within the position caps.
  - CPU value = upgrade over the weakest starter + depth need + urgency (other upgrades left at the position), weighed by each team's strategy (best available, positional, value).
- **Depth charts** (`league::depth`):
  - Automatic by OVR, with per-position overrides.
  - The line goes end, tackle, tackle, end.
  - The fullback is the second RB unless one is named (an RB or a TE).
  - Returner: named, or the most dangerous non-starter.
  - Injured players sit.
- **Fatigue and injuries** (`sim::wear`, plan §5.6, D16):
  - Energy drains per snap by position, STAMINA and effort, and recovers off the field and at breaks.
  - Tired players lose a little speed and acceleration.
  - Starters below a position's threshold rotate out for the next fresh backup at their spot.
  - Injury risk = per-snap risk + tackle impact energy (`Play::impacts`), × DURABILITY and fatigue.
  - An injury means out for the game plus 0–2 weeks (55/30/15%); a position with nobody left borrows a neighbor (the punter kicks).
- **Training** (`league::training`, D20):
  - 3 focus points a week on (position group, attribute), with shrinking returns and a weekly cap.
  - Intensity: Light/Normal/Hard trades growth against kickoff energy and practice injuries.
  - One install per week against the opponent's tendencies, from a scouting report.
  - Move unlocks; CPU teams plan their own weeks.
- **Season** (`league::season::Run`):
  - Draft → 14 weeks → playoffs (3 division winners + 1 wild card; 1 v 4, 2 v 3, final) → awards.
  - Standings break ties by head-to-head, point differential, then a seeded coin.
  - Each game has its own seed, so a run replays exactly from its save.
- **Stats** (`sim::player_stats`, `league::stats`):
  - Per-player lines credited from play events; they add up to the team lines (tested).
  - Season and postseason totals and leaders.
  - Awards: MVP, OPOY, DPOY, both rookies of the year, All-League.
  - Rating percentiles against everyone generated at the position.
- **Saves:** `Run::save`/`Run::load`, versioned JSON (about 1.3 MB a season; zero stats are left out). Loading another version's save is refused. IndexedDB storage comes with the Phase 7 screens that use it.
- **API:**
  - WASM `League` class: state, teams, rosters, players, draft, depth chart, training and scouting, sim week, standings, schedule, box scores, leaders, awards, save and load.
  - `web/scripts/league-run.mjs` plays a whole run through it: drafting, training, a save and reload mid-season, champion.
  - Harness: `season [seed]` and `seasons [n] [seed]`. `determinism` also replays a whole run.
  - CI runs `seasons 2` and the WASM league run.
- **Sim hooks:**
  - `Profile` gains an `id`, STAMINA (`drain`) and DURABILITY (`fragility`).
  - `Physical` gains STRENGTH, which scales `force()`.
  - Squads can name a returner.
  - `GameConfig::wear` turns fatigue and injuries on.
  - `BoxScore` carries player lines and injuries.
  - The sim crate compiles optimized in dev builds, so tests that play whole seasons stay quick.
- **Metrics:**
  - Speed: a run takes about 6 s natively on one thread, and about 6 s in WASM through the API.
  - `seasons 24` (league rosters, fatigue and injuries on):
    - 32.6 points per team; 3rd downs 43.5%.
    - Passing: 68.1% completions, Y/A 8.9, INT 2.1%, sacks 4.1%. Rushing: 3.8 YPC.
    - 1.04 injuries per team-game.
    - Snap shares: RB1 77%, WR1 96%, TE1 71%, DL starters 61–80%, LB1 94%, CB1 94%.
    - Season leaders: 5,440 passing yards, 1,350 rushing, 1,480 receiving, 22 sacks, 6 INTs (14 games).
    - Team strength after the draft varies by σ 0.9 OVR, and it predicts win% weakly (r ≈ 0.15–0.25).
  - The sim itself responds strongly to ratings: a team made 10 OVR stronger wins 96% of its games.
- **Known gaps.**
  - League games score about 3 points per team more than exhibition games (29.7 across squad pools), and sack less. Causes:
    - The talent spread (stars beat the contests more than scrubs lose them).
    - Rotation, which puts weaker backups on the defensive line.
    - The rating mapping's small departures from the placeholders (agility, the strength-based tackle-breaking moves).
  - Phase 8 tunes the bands. Correction: Phase 5's 27.8 points per team came from one squad pool; across pools it's about 29.7.
  - Formations never flip, so the strong side is always the offense's right. The 3-technique tackle (DtR) and the weak-side end (DeL) get most sacks: about 7× and 2× their counterparts across the line. Per-player stats make this visible (one lineman gets 60–75% of his team's sacks). Mirroring formations is a sim change for Phase 8.
  - Backs draw 35% of targets (a Phase 2 trait), so RBs lead the league in receptions and often win MVP.
  - Leagues come out level (σ 0.9 OVR after the draft), so the draft decides less than intended; Phase 8 tunes draft difficulty.
  - Playoff games and the human team's games are headless; watching or coaching a league game is Phase 7.

Ratings expansion (after Phase 6).
- **Every player-like constant is now a rating.** Every tunable number in the sim was sorted, and the ones that describe a player rather than physics or the rules were kept. Each became a per-player setting (`sim::skills::Skills`, plus `recovery` and `severity` on `Profile`), and each has a rating (§4).
  - 58 new attributes; 84 in all. They're grouped (`Attr::group`) and marked skill or style (`Attr::kind`), each with a one-line description (`Attr::about`). The WASM player view now carries name, group and style per rating.
  - The setting's default is the old constant, so an average player plays exactly as before. The exhibition hash is unchanged (`2bce988c5c94271b`, native = WASM).
  - The juke, spin, stiff arm, truck and hurdle each have their own rating (JKM, SPM, SFA, TRK, HRD). They used to be read from ELU and STR, and ELU now sets only how often a carrier tries a move.
  - OVR weights take in a few of the new ones per position (QB: PRO, PKT, QKR, DAC; OL: PNC, ANC, RBP; DL: BND, HLD; CB: PRS, CLS, BSK; P: HNG, PIN; and so on). Installs drill some of them too.
  - Save version 2: the ratings list grew, so version-1 saves are refused.
- **Left out, on purpose:** field geometry, rules, clock and physics constants; coaching (`calling`); the shapes of the contests (rock-paper-scissors table, logistic slopes); and per-play randomness. Coaching traits could become coach ratings later.
- **Metrics** (`seasons 12`): 31.8 points per team, comp 68.2%, Y/A 8.8, sacks 4.1%, YPC 3.7, 1.06 injuries per team-game. That's level with before, as expected, since the new ratings average out to the old constants.

Phase 7 done (UI and presentation).
- **The run in the browser** (`web/src/App.svelte`, `screens/`): title (new run with seed, team and injuries; continue; hall of fame), draft, roster, depth chart, training, the week hub, the game, the week's results, and the league (standings, schedule with every box score, leaders, playoffs, awards). The Phase 5 viewer is still at `?viewer=1`.
- **Q1 styles** (`app.css`):
  - Tabletop: felt and wood for menus, the draft and rosters. Players are cards on team colors with number, name, position, OVR and key grades (R2, no portraits). A card opens every rating by group, with grade, value, percentile and what it does.
  - Film room: chalk on slate for the depth chart, training and the coach's decisions in game.
  - Broadcast package in game: a score bug with team-color blocks and timeouts, down and distance, the play call before the snap, a lower third with each play's result (role labels turned into names), and a full-width banner for touchdowns, turnovers, field goals, safeties and blocks.
- **Watch modes (Q2)** (`sim::broadcast`):
  - Watch the game, key moments, sim with highlights, or plain sim. Every mode plays the same full-length game; with no coach the result is byte-identical to the headless sim (tested natively and through WASM).
  - Key moments: plays run headless one at a time, and the ones the key-moment rules pick are shown from the snap. They're labelled by situation ("3rd down", "Red zone"), not by result, so nothing is given away.
  - Any play the highlight rules pick goes into the reel in every mode, so the reel is ready at the final.
- **Highlight rules are data (R3)** (`sim::highlights::Rules`): scores (and tries), turnovers, 3rd and 4th downs, the red zone, the last 2:00 of a half, big plays (20+ passing, 15+ rushing) and sacks, each a switch, with the thresholds as fields. The week hub sets the key-moment switches. The reel drops tries and the down-and-distance rules.
- **Replays (§7):** every play keeps its pre-snap state (`world::Replay`) and runs again exactly. Instant replay, key moments and reel clips all use it, from any of the three cameras.
- **Controls:** pause; 0.5×–8×; three cameras; replay; sim to the next quarter or the final; box score, play-by-play and reel drawers; jersey numbers or roles on the tokens. Keyboard: space, R, 1–3. Phone: tap the field to pause, swipe to change camera; layouts reflow down to 390 px wide.
- **Coach mode (P3):** for your team in full-game and key-moment modes. Either call every snap, or call plays only in chosen situations (`game::Situations`: 3rd down, 4th down, red zone, two-minute, 2-point tries); timeouts late in a half, 4th downs and tries are always asked. There's no timer, and it can be switched off mid-game.
- **The week in two steps** (`Run::start_week`, `Run::human_game`, `Run::finish_week`): training runs first. The human team's game is built exactly as the headless sim would build it, and the watched box score replaces the headless one. A started week is saved with the run (`pending`).
- **Audio (Q4, R1)** (`lib/audio.ts`): all synthesized with Web Audio. Snap, catch, hits (louder for big hits), kicks, the whistle, a crowd bed that swells and groans, a scoring sting, and a menu music loop. Volume, mute and music are saved. Menu music is off until turned on.
- **Saves (1C) and the hall of fame (P5)** (`lib/store.ts`): IndexedDB, one slot per run, rewritten after every change. A finished run enters the hall once, with its record, finish and your players' awards.
- **Sim and WASM additions:**
  - `PlayRecord` carries the score before, the snap's clock, the play kind, outcome, yards and turnover flag.
  - `World::from_game`, `skip_play`, `run_play`, `sim_until`, `replay`; snapshots and play info for replays.
  - `PlayInfo` players carry their ids.
  - WASM `Broadcast` class; `League.watch`, `startWeek`, `finishWeek`, `finishWatched`, `upcoming`, `names`; `ratingInfo`, `installInfo`.
  - `league-run.mjs` now watches games in each mode (one coached) and checks the uncoached ones against the headless sim.
- **Time (P2):** key moments average about 71 plays of 158, or 7.7 minutes a game at 1×. A 16-game season is about 2 hours at 1× and 1 hour at 2×. Watching every snap is 18 minutes a game at 1×; sim with highlights shows a reel of about 16 clips, 2 minutes a game. So the 2-hour season holds for key moments at 1.5× or faster, or a mix of modes. Trimming the default key-moment list (3rd downs are the biggest share) would make it hold at 1×.
- **Not checked:** I haven't listened to the audio or played on a real phone. The screens were checked in headless Chrome at desktop and 390 px widths, with the sound muted.

Phase 7 playtest fixes.
- **The draft matters more** (`league::team`, `ratings::OVR_CENTER`):
  - Base rosters sit a little under an average starter (`BASE_LEVEL` −0.35σ), and the prospect curve moved up (`PROSPECT_BASE` −1.0, `PROSPECT_SCALE` 1.0; the cap is unchanged).
  - In an all-CPU draft, every pick in the first five or six rounds becomes a starter somewhere, against about three rounds before.
  - The average starter after the draft is still q ≈ 0, so play is unchanged (`seasons 8`: 31.4 points per team against 31.9; completions, Y/A, YPC and sacks level).
  - Team strength now predicts more: r(strength, win%) 0.24 against 0.15, and the champion's strength rank averages 4.0 of 12 against 6.8.
  - OVR's center moved from 60 to 65, so the first round shows in the high 80s. The draft's OVR constants moved with it (`EMPTY` 45, `DEPTH_FLOOR` 50, strength's empty slot 35).
- **Draft:** "Next pick" makes one CPU pick at a time (`Run::draft_next`), and each pick is announced with the player's position and OVR. Your pick no longer sims ahead to your next one.
- **OVR everywhere:**
  - An OVR is a badge colored by the player's tier at his position among rostered players: gold top 5%, purple top 10%, blue top 25%, grey bottom 25%. Jersey numbers are small and plain ("#12"), so the two aren't confused.
  - Badges appear on cards, the roster, the box score, leaders, standings, the schedule and draft picks.
  - On the field, jersey numbers are drawn in the same tier colors.
  - Team OVRs (`team::ratings`): overall, offense, defense, and each position group's starters, with their league rank on the roster screen.
- **Roster:** a formation view (starters where they line up, backups as small chips under them, special teams) or a compact list with key ratings and season lines.
- **Training:**
  - Focus choices are the ratings in that position's OVR, most important first (`training::focus_options`).
  - Your team starts with the CPU's focus for its roster after the draft, and the plan carries over week to week (the screens say so).
  - The week page runs practice first and shows what it did (`PracticeReport`: rating gains, OVR changes, moves, practice injuries) before the game.
- **Week page:**
  - Both teams' OVRs and your team's leaders.
  - The schedule ahead.
  - Players of the week: league-wide offense, defense and rookie, and each team's player of the game (`Run::players_of_week`).
  - "Sim to the playoffs" (`Run::sim_to_playoffs`).
- **In game:**
  - The box score refreshes while it's open.
  - Box scores use the colors teams wear on the field.
  - Receiving reads Tgt, Rec, Yds.
  - The routine end-of-play whistle plays only at 1× or slower.
- **Type:** display type is Barlow Condensed (bundled, OFL) instead of falling back to Impact.
- **Fixed:** the nav bar's record didn't update after a sim. Jersey numbers were already unique within a team (checked over 39 drafts); the same number on both teams is normal.

Phase 7 playtest fixes, round 2.
- **OVR is a percentile scale** (`ratings::ovr`, `team::rostered_qualities`). This replaces the center-65 change above.
  - The raw weighted score is mapped through each position's own distribution among rostered players: base rosters plus the share of prospects a draft keeps. The distribution is sampled once (`SCALE_SAMPLE` 4000) at knots from −2.5σ to +2.5σ.
  - The same OVR means the same rank at every position: median 60 (`OVR_CENTER`), top 25% at 67, top 10% at 73, top 5% at 77, bottom 25% at 53 or less (`TIERS`, `BOTTOM_TIER`; the web reads them through `tierInfo`). Over 12 seeds the 25th, 50th and 95th percentiles now spread 52–55, 59–61 and 74–78 across positions, against 51–59 and 73–79 before.
  - Bottom-25% badges are red-salmon instead of grey, so they stand apart from the middle half.
  - Old saves show the new OVRs; nothing stored changes.
- **New defensive fronts** (`personnel::DefPackage`, `defense`, `calling::defense_weights`): 3-3-5 Odd (a nose and two wide ends, three stacked backers); 5-2 (a fifth man on the line outside the strong end); and the nickel mug, with both inside backers in the A gaps. The mug is called more by blitz-happy defenses. The 5-2 and Base are favored in short yardage. A zone call drops one backer to rush when the front has more defenders than zones.
- **Backs stay in to block** (`play::assign_offense`): on pass plays whose back has a check route, the first back blocks when five or more defenders crowd the line (`STAY_IN_FRONT`), or 15% of the time anyway (`STAY_IN`). A back blocks on 21% of pass plays, against 13% before; sacks went 4.8% → 5.2%.
- **Fewer fair catches** (`kicking::FAIR_CATCH` 2.0 → 1.7): 59% of punts are returned, against 51% (`plays 20000`). The NFL is about 40%, so this already leans toward returns. Fair catches are now mostly short midfield punts with the gunners arriving.
- **Kickers do miss:** 84–85% on field goals and 96% on extra points.
- **Playbook sliders** (Training; `Season::set_playbook`): the team's pass/run share, pass depth, run direction, personnel, blitz, man coverage, two-high safeties and 4th-down aggression, each clamped to `PLAYBOOK_RANGE`, with the league average marked.
- **Stats page** (League → Stats; `League.seasonLines`, `League.teamTotals`): every player's season line, sortable, by category (passing, rushing, receiving, defense, kicking, returns), filtered by team and position, regular season or playoffs. A teams table shows per-game offense and defense with the top and bottom three in each column marked.
- **Using the space:**
  - Standings no longer overflow.
  - Playoffs are a bracket.
  - Awards and All-League are cards with stat lines.
  - The season-over screen has summary tiles, the awards, your honors, your leaders and final standings.
  - Training is three columns.
- **Players:**
  - A card opens on the position's key ratings.
  - Roster cards and the list show each player's top three traits.
  - In game, tokens show roles by default, and the ball carrier's name rides under him.
- **The hall of fame** never resets. It lives in IndexedDB; deleting a run keeps its entry, and only clearing the site's data removes it.
- **Metrics** (`seasons 8`):
  - 30.8 points per team (31.4 before); 3rd downs 41.4%; completions 66.3%.
  - r(strength, win%) 0.25; the champion's strength rank averages 5.9.
  - The exhibition hash is now `89a2c9584e925c88` (native = WASM).

Phase 7 playtest fixes, round 3.
- **Kickers and punters are drafted** (`team::PROSPECTS`, `draft::SPECIALIST`): six of each in the pool, a cap of two per team. A CPU team takes one only as an upgrade on its own, at 0.7 of a position player's value. Over 6 seeds, 19 were drafted, 1 of them in rounds 1–3.
- **Zone coverage counts for corners:** CB OVR weighs ZCV as much as man coverage (3.0), and safeties' ZCV went 1.0 → 2.0.
- **Lighter nameplates:** the name under the ball carrier is smaller (3 × 0.75 instead of 5 × 1.25), on a 28% fill instead of 72%, with a dark outline for legibility.
- **New plays** (`playbook`, `play`, `run_game`, `qb`):
  - RB Screen: the line lets its rushers through (`SCREEN_RELEASE`), then leads the back.
  - Bubble Screen: two receivers stalk-block for the bubble.
  - Flea Flicker: a handoff, a run fake the secondary may bite on (`FAKE_BITE`), and a pitch back to the QB (`FLEA_PITCH`).
  - HB Pass: a toss sweep. The defense bites harder (`SWEEP_BITE`). The back rolls toward the sideline (`HB_ROLL`), and if nothing is open within `TRICK_LOOK` he runs it.
  - QB Draw (from the gun, A gap) and QB Power (from the gun): the QB carries, and the back leads on Power.
  - Zone Read: the backside end is left unblocked. The QB reads him after riding the mesh (`READ_RIDE`): he keeps it if the end crashes and hands off if he sits. A crashing end squeezes the B gap; a sitting one takes the D gap with contain.
  - The trick plays are rare by weight (`PassConcept::weight`, `RunConcept::weight`). Gun-only runs aren't called from under center (`OffenseCall::legal`).
  - Measured over 200 plays each: Zone Read 2.8 yd (keeps 2.0, handoffs 3.6), QB Draw 2.0, QB Power 2.8, RB Screen 5.5 (89% completed), Bubble 5.9, Flea Flicker 20.3 (82 of 179 completed), HB Pass 10.2 (47 of 198 completed, mostly big gains or throwaways).
- **Simming many weeks no longer hangs the page** (`Hub.svelte`): "Sim to the playoffs" and "Sim to the end of the season" go one week at a time and yield between weeks. An overlay shows progress, with "Stop after this week". A week takes about 0.45 s, and the page answers input in between.
- **No rookie awards:** every good prospect is drafted and starts, so rookie of the year and rookie of the week were just "best player who was a prospect". They're gone from awards, players of the week and the stats screens.
- The play-by-play says "QB keeps it" on a zone-read keep.

Phase 8 done (realism and balance); playtest sign-off pending.
- **Bands, enforced** (`harness bands`, run in CI). League seasons, 8 runs, seed 1:

  | Metric | Before | Now | Band |
  |---|---|---|---|
  | Points per team | 30.8 | 22.9 | 20–25 |
  | 3rd-down conversion | 41.4% | 38.0% | 37–43 |
  | Completion % | 66.3 | 65.1 | 62–67 |
  | Y/A | 8.8 | 6.86 | 6.5–7.5 |
  | INT rate | 2.1% | 2.2% | 2–3 |
  | Sack rate | 5.2% | 7.4% | 6–8 |
  | YPC | 3.7 | 4.40 | 4.0–4.6 |

  Other seeds land within about a point of these. What moved them:
  - Deep throws need more room (`qb::DEEP_FROM` 20 → 15 yd, `DEEP_NEED` 0.06 → 0.13 per yard). Throws of 20+ yards fell from 19% of targets to about 11%, and QBs hold the ball longer, so sacks rose. The opening bar went 1.3 → 1.6.
  - QB aim error is wider (THA maps to 0.075–0.02 rad, was 0.06–0.01; the exhibition pool's QBs 0.03 → 0.04).
  - Defenders hold more of the balls they get to (`passing::DEFENDER_HANDS` 0.6 → 0.8).
  - Run blockers have a slight edge (`trench::RUN_DRIFT` 0.015 → −0.01).
  - The play clock runs a little longer between plays (`game::RUNOFF_NORMAL` 35–39 s, was 32–38).
  - The expected-points tables were regenerated for the tuned sim (`harness ep 2000`). Teams now go for it on 4th down 1.25 times a game, converting 58%, against 1.9 times at 62%.
- **Formations mirror** (`Formation::align_side`, `play::STRONG_TO_FIELD`): the strong side goes to the wide side of the field 75% of the time, and to either side at random from the middle. The defense already read strength from the alignment. Sacks by role are now even (DT 207/162, DE 169/158 per 20,000 plays), against 7× and 2× before.
- **OVR predicts winning more:**
  - Team strength's slot weights (`team::starters`) moved halfway from the first guesses toward what wins in the sim. `harness seasons` now regresses win% on every position group's OVR at once. The QB and the D-line are worth about 1% of win% per OVR point, backs and the O-line about 0.6%, the secondary 0.2–0.4%, linebackers and specialists next to nothing.
  - Base rosters are leveled with these weights too.
  - Over 48 runs: σ 1.5 OVR after the draft, r(strength, win%) 0.43, and the champion's strength rank averages 3.8 of 12. Before: σ 1.0, r 0.25–0.30, rank 5–6.
- **Draft difficulty** (removed in the next round's fixes; `draft`, `Run::misjudged`): CPU scouts misjudge each prospect by a fixed amount for the run. Each team's spread is drawn from 3 to 12 OVR (`SCOUT_BEST`, `SCOUT_WORST`). Bad scouting teams reach for busts and pass on gems, and a player who reads the ratings has an edge over every CPU board. It's tuned once for everyone (P4), and saves are unchanged, since the misjudgments come from the run's seed.
- **Coach mode against the AI** (`harness coach`, `calling::offense_options`, `defense_options`): the recommended call is now Smart's own draw. It used to be the heaviest of three draws, which beat the AI for free (59% against 54% from the same side over 1,000 games). Over 1,000 games, always taking the recommendation now wins 48.0% against the AI's 51.2% (±1.6). Always taking the second option (the other kind of call, such as a run on 3rd and long) wins 36.5%. The third is another free draw (55%). Picking at random wins 46.5%. So coaching gains nothing for free, and judgment is what earns an edge.
- **Not done:**
  - One pass rusher still gets most of a team's sacks in league seasons (the leader averages 23 in 14 games). By role they're even now, so this is talent: the rush contest favors the better player steeply.
  - QB Draw (2.0 yd) and Zone Read keeps (2.0 yd) run below their real-life value.
- The exhibition hash is now `02b58f5e63637d52` (native = WASM).

Phase 8 playtest fixes, round 1.
- **Draft screen:**
  - "Top needs" (`draft::needs`): each position's starting talent and depth in one score. Every starting slot below an average starter (`STARTER_BAR`, 66) counts the gap at its weight in team strength, so a weak QB outweighs a weak linebacker; each player short of the recommended depth (`depth_target`: starters plus backups) counts `MISSING_BACKUP`. The top five are listed with why ("weak starter (56 OVR) · thin: 4 of 5"); clicking one filters the board.
  - The roster counts read "have/recommended", red when short, white when enough, green when there's more than enough.
  - The clock shows "Round 3 of 9, pick 5 (29 of 108 overall)".
  - "Take the suggestion" names the position.
  - A prospect's full card has arrows (and the arrow keys) to step through the board as filtered, and a Draft button. The roster screen's cards step through the roster the same way.
- **Player card:** the bars are gone. Each rating's value and grade are colored by its percentile at his position (strong green for the top 10%, light green the top 25%, light red the bottom 25%, red the bottom 10%; styles aren't colored). Each group is its own panel with a grade and a percentile, on the ratings his OVR counts in it (`ratings::group_weights`), or on all its skills if it counts none. Key ratings come first.
- **Moves explained:** a ball carrier's card lists the spin and the hurdle, which he has, what each takes ("needs SPM 55 (has 37)"), and what it does. Every carrier jukes, stiff-arms and trucks; without the spin or the hurdle he just never tries them.
- **Installs become the game plan** (`training`): the install was a free bonus whose only decision was "pick the biggest number" (a factor under 1 was a smaller bonus, never a penalty). Now a game plan costs one of the three focus points and installs the best one automatically (`best_install`). The Training screen shows each install's bonus in rating points against this opponent. CPU teams game-plan from halfway through the season, in the playoffs, or when the best install's factor is at least 1.3. The install is fixed at practice (`Team::prepared`), so changing the plan after practice doesn't change Sunday.
- **Offensive line builds** (`Style::Tackle`, `Guard`, `Center`; OT, OG and C on cards): tackles are taller with quicker feet and better pass blocking, guards heavier and stronger run blockers, centers smaller with better protection awareness and blocking in space (`ratings::OL_SHIFTS`, which sum to zero over a line, so the average line is unchanged). OVR is the same formula for all three. The auto depth chart starts the best five and lines them up LT, LG, C, RG, RT by build, a spot nobody is built for taking the best left (`depth::arrange`); set by hand, anyone plays anywhere. The depth chart labels the spots and shows each player's build. Saves from before get builds on load, in their line's order (`Run::give_linemen_builds`).
- **Slide protection** (`play::slide_protection`, `SLIDE_RANGE`, `SLIDE_COST`): a pass blocker with nobody to block helps on the rusher near him likeliest to beat his man, rather than the nearest one, and `trench::help` gives him that double first. The league's sack leader went from 23.2 to 20.5 a season (48 runs); bands unchanged.
- **Saves during a multi-week sim:** the run is saved after every week, so leaving mid-sim loses nothing (it used to save once at the end).
- **Box score summary tab** (the default): each side's starting QB, leading rusher and two leading receivers with their lines.
- Measured after: all seven bands pass on seeds 1 and 9; over 48 runs r(strength, win%) 0.45, champion's strength rank 3.8. The exhibition hash is now `903409d83a968838` (native = WASM).
- **CPU teams draft on true ratings** (`draft::choose`): the scouting misjudgment from Phase 8 and the board noise are gone, by playtest request. Every CPU team (and the suggestion) sees each prospect's real OVR and takes the best on its board, so the same roster and pool always give the same pick; boards differ only by strategy and need. Over 48 runs: strength σ 1.3 OVR after the draft (was 1.5), r(strength, win%) 0.41, champion's strength rank 4.2; bands unchanged.
- **Found, not fixed:** backs get 40% of targets (TEs 26%, WRs 34%; the NFL is about 20/20/60). It predates this round and shows plainly in the new summary tab: QBs check down too readily. A retune of the progression would move the passing bands, so it's its own job. (Taken up in round 2.)

Phase 8 playtest fixes, round 2.
- **Who the QB throws to** (`qb`): about 30% of throws came when he was about to be hit, and he then threw the most open of all his reads, which was nearly always the back right in front of him (48% of those throws). Now, about to be hit, he only throws to receivers in front of where he's looking (`PANIC_VIEW_COS`); late in the down he still throws the best of all of them.
- **Backs block more** (`play`): a back on a check-release stays in `STAY_IN` 30% of the time (was 15%), and 70% on concepts that throw 12 yards or deeper (`STAY_IN_DEEP`, `MAX_PROTECT_DEPTH`: max protection for a shot). Backs block on 30% of dropbacks (was 22%).
- **Deep zones** (`coverage::zone_goal`): an outside deep zone's band now runs to the sideline, so a go route up the sideline can't get outside the half-field safety and leave him playing a seam. With two or more deep routes in his band he stays deeper than the deepest and leans `DEEP_SHADE` (0.3) of the way from his landmark toward the middle of them, instead of jumping 65% of the way to whichever was deepest that instant.
- **Recalibration:** with fewer dump-offs, completion % fell and points rose, so throw spread is 8% tighter (`ratings::profile` accuracy 0.069–0.0185, the placeholder QB's 0.037), and the deep safety's smaller lean gives back the points.
- Measured after, 8 runs, seeds 1 and 9:

  | | Before | Seed 1 | Seed 9 |
  |---|---|---|---|
  | Targets WR / RB / TE | 41 / 41 / 18% | 46 / 32 / 22% | 46 / 32 / 22% |
  | Points per team | 23.0 | 23.9 | 23.8 |
  | Completion % | 65.5 | 63.9 | 63.9 |
  | Y/A | 6.99 | 7.23 | 7.20 |
  | Sack % | 6.9 | 7.8 | 7.2 |

  All seven bands pass. Backs are still above the NFL's ~20%: most of the rest is designed (screens, back-first concepts) or a true checkdown at the end of a progression. Over 48 runs: r(strength, win%) 0.38, champion's strength rank 3.0. The exhibition hash is now `450ec8beae262333` (native = WASM).
- **Rotation** (`wear`): a tired starter went to the backup's spot, and the RB's backup spot is the FB slot, so the starting back came back in at fullback (and a tired TE1 played TE2 in 12 personnel). Now the backup takes his spot and he goes to the back of the line; `STARTERS` counts two RB slots (RB and FB) and two TE slots. The defensive line still trades ends for ends.
- **Box score summary:** no targets or yards per carry, and no "0 TD".
- **Team stats:** point differential and yard differential a game, Y/play allowed, turnover differential.
- **Standings:** the current streak ("W3", "L1"; three or more in green or red).
- **Uniforms:** the three dark greens are gone; saved teams that wore one get its replacement on load (`names::RETIRED_COLORS`).
- **No whistle** sound.
- **Division games** are tagged on the week screen (the matchup and your schedule), the schedule and the results; **your team** is marked YOU on the score bug, with a gold underline.
- **Hall of fame:** remove one season, or clear them all. Removed seasons stay on file hidden, so reopening that finished run doesn't put it back.

Phase 8 playtest fixes, round 3.
- **Why top receivers weren't targeted** (`harness seasons` now prints target shares by depth): the league's WR1 got 10% of his team's targets, WR2 19%, RB1 25%. Three causes, in order of size:
  - *Personnel:* receivers filled formation slots in the order a formation listed them, and X is listed first, so WR1 always played X; in 11 personnel the slot (H) got WR2 and Z got WR3. Now they fill by rank (`Squad::take`): X is WR1, Z WR2, H WR3, A WR4; Y is TE1, U TE2.
  - *Routes:* X was never a concept's first read, and in eight concepts he ran a deep clear-out the QB never read (Levels, Y-Cross, Drive, Mills, Sail, Post-Wheel, Flood, Dagger's post). He now has intermediate routes he is read on, and is the first read in Quick Outs, Comebacks, Slant-Flat, Double Ins, Curls, Dig-Out and Outs.
  - *QB:* the bar ignored who was running the route. A good route runner now gets a tighter window (`qb::TRUST` per unit of `route` skill from 0.5), so a back needs more room.
  - Not separation: separation at the catch was the same for WRs, TEs and backs.
- **Checkdowns:** a back on a check-release stays in `STAY_IN` 50% of the time (was 30%). The bubble screen (weight 1.6, was 0.6) goes to the weak-side slot first, not the strong side's (often the tight end); the RB screen's weight is 1.2 (was 0.8).
- **Fullbacks are tight ends** (`personnel`): the FB slot takes the TE after the formation's own (TE2 in I-Form Pro and Strong I, now 12 personnel; TE3 in I-Form Tight, now 13), the next RB with no TE left, or whoever the depth chart names. New two-back sets with two real backs (`Rb2`, 21 personnel): Gun Split Backs and Pistol Pony. Rotation rests two RB slots and three TE slots (`wear::STARTERS`).
- **Goal line** (`DefPackage::GoalLine`, `calling`): a 5-3 front with a nose tackle (the next DL) for the strong safety, linebackers at 3 yd, man coverage only (`DefPackage::allows`). It comes in inside the 2 and on 3rd/4th and 1 (`GOAL_LINE`, less against 11 and 10 personnel); in short yardage the light packages keep `SHORT_LIGHT` of their weight. Inside the 2 and on 3rd/4th and 1, defenses now play the goal line 43% of the time, base 31%, the 5-2 15%, and nickel or dime 8% (`harness nfl`).
- **Coverage plays where the receiver is going** (`coverage`), as v1's did: a man defender's spot is projected `MAN_LEAD` (0.3 s) along the path he sees; underneath zones play the receiver `ZONE_LEAD` (0.6 s) ahead and `UNDERCUT` (1 yd) toward the QB, in the lane; deep zones split the difference between where the threats will be in `DEEP_LEAD` (0.5 s). Deep zones keep `OVER_THE_TOP` 3.5 yd (was 2.5). No coverage spot goes past `END_LINE_ROOM` inside the end line (safeties used to chase routes out the back of the end zone).
- **Retune:** the QB's opening bar is 1.3 yd (`OPEN_EARLY`, was 1.6), so he throws sooner.
- Measured after: all seven bands pass on seeds 1 and 9 (points 24.4/24.5, 3rd down 38.3/38.8%, comp 63.0/63.0%, Y/A 7.07/7.09, INT 2.65/2.68%, sacks 7.1/6.5%, YPC 4.39/4.41). Over 48 runs: r(strength, win%) 0.44, champion's strength rank 4.2. Targets by depth: WR1 15%, WR2 12%, WR3 16%, WR4 8%, TE1 18%, TE2 5%, RB1 20%, RB2 6% (WR / TE / RB about 51 / 24 / 26%, from 41 / 41 / 18% two rounds ago). The exhibition hash is now `439e7ab76aa296cf` (native = WASM).
- **Against the NFL** (`harness nfl 4`, week-one rosters; NFL values approximate):

  | | Sim | NFL |
  |---|---|---|
  | Time to throw | 2.46 s | 2.75–2.85 s |
  | Depth of target | 9.4 yd | 7.8–8.2 yd |
  | Completed air yards | 6.8 yd | ~6.0 yd |
  | Yards after catch | 4.6 yd | 5.2–5.5 yd |
  | Separation at the catch | 4.4 yd | ~3 yd (NGS counts incompletions too) |
  | Targets behind the line / 0–9 / 10–19 / 20+ | 9 / 65 / 14 / 12% | ~18 / 43 / 26 / 13% |
  | Scrambles | 7.3% of dropbacks | 4–5% |
  | Yards before / after contact per carry | 0.9 / 3.4 | ~1.4 / ~2.9 |
  | Runs stuffed (0 or less) | 8.6% | ~17% |
  | 10+ yd runs | 9.8% | ~11% |

  Found, not fixed: too few throws behind the line and at 10–19 yards and too many at 0–9; the ball comes out early; too many scrambles; runs meet first contact too soon but are stuffed too rarely (runners fall forward through contact).
- **Watching:** any game of the week can be watched from the week screen ("Around the league": Watch or Key moments), including the playoffs once you're out. It's the same game the week records (`Run::pending_game`); watching another team's game has no coach mode, and with a game of your own still to play it goes back to the week. With a game of your own, other games open after practice.
- **Awards:** two runners-up for each award, and an All-League second team. The awards tab lists the first and second teams side by side by slot, and counts each team's selections.
- **Big-play banner:** a touchdown is the scorer's team's (a kickoff or punt return TD showed the kicking team), a safety the defense's.
- **Title screen:** sound and music controls.

### Phase 8 playtest fixes, round 4

- **Deeper base rosters** (`team::BASE`): 40 players, was 35. One more WR (5), OL (8), DL (7) and CB (5), and a third TE (3) for the TE3/FB slot. Every team still gets the same total strength, and the extra players are backups (`BACKUP_DROP`).
- The extra depth raised scoring by about a point (24.4 → 25.4 per team over 48 runs): fewer weak fill-ins after injuries and in rotations. To bring it back down, defenses read run sooner (the `diagnose` base drops about 7% for DL, LB, CB and S: DL 0.28 s, LB 0.42, CB 0.57, S 0.52) and pass rushers gain a little more per rep (`trench::DRIFT` 0.034, was 0.03). A faster man-coverage mirror and a tighter zone squeeze were tried and changed nothing measurable, so they were left out.
- Measured after: over 48 runs, points 24.6 per team, Y/A 7.30, YPC 4.27, sacks 6.5%, r(strength, win%) 0.39. All seven bands pass on seeds 1 and 9 (points 24.3/23.7, YPC 4.23/4.20). Runs still aren't stuffed often enough (8.0% vs. NFL ~17%). The exhibition hash is now `71936bed9020942f` (native = WASM).
- **The best receivers line up on the primary reads** (`play::feature_receivers`). WR1 always lined up at X, but about half the concepts read the strong-side slot first, so WR3 out-targeted WR1. Now, on `FEATURE_ALIGN` (70%) of normal pass plays, the best wide receivers (by depth rank) move to the concept's first `FEATURE_READS` (2) wide-receiver reads, the slot included; the rest fill in by rank. Having the QB read his best receiver first instead was tried and barely moved anything: the concepts are timed, so he'd wait on a late route and get pressured.
- **Down and distance** (`qb::STICKS`): past his first read, and when he's late or about to be hit, a throw caught short of the line to gain counts `STICKS` (0.1) yd less open per yard short (up to 8), times 0.25 / 0.5 / 1 / 1 by down. Screens and the in-rhythm first read are exempt. `PlaySetup` now carries the down and the yards to go. Its effect on backs is small: RB1 targets went 20% → 19% at 0.1 and → 17% at 0.3, but at 0.2 and up completions fall out of band (61–62%). The QB passes up open check-downs and throws the ball away more under pressure.
- Where backs' targets come from (temporary counters, 8 runs, STICKS 0.3): screens 18%, first read 5%, later reads 34%, the late fallback 8%, and about to be hit 34%. About a third of all throws come with a rusher on him, and the sim throws the ball away much more than the NFL does. Fixing that is the next lever for check-downs. Tried and reverted: `DEEP_NEED` 0.17 (fewer points, more back targets) and `STAY_IN` 0.65 (completions out of band).
- Measured after: targets by depth WR1 22%, WR2 15%, WR3 10%, WR4 5%, TE1 18%, TE2 5%, RB1 19%, RB2 5% (NFL 2023–26: 23.0 / 15.0 / 9.5 / 5.6 / 14.7 / 5.4 / 10.4 / 4.8). Over 48 runs: points 25.0, comp 63.1%, Y/A 7.38, sacks 6.7%, r(strength, win%) 0.37. All bands pass on seeds 1 and 9 (comp 62.8/62.8%). The exhibition hash is now `4259657c8c8ef4b5` (native = WASM).

### Phase 8 playtest fixes, round 5

- **Kneels** (`game::can_kneel_out`): the end-of-half rule kneeled on any down with 30 s left inside the team's own 45, so on 4th down it handed the ball over, often in field-goal range. The clock check also assumed a 2 s kneel and a 40 s runoff, when the runoff can be 36 s (and in a two-minute drill at the half, 11–17 s). Now a team kneels only when kneeling every down left surely runs the clock out: each kneel counts the play's `KNEEL_TIME` and each gap the shortest milking runoff; in the 4th quarter the defense's timeouts count too. A team kneeling out the half milks the clock between kneels. Fixing it took scoring from 24.9 to 24.5 per team and timeouts from 2.7 to 2.0 per team-game: the giveaway had been handing out a two-minute drill most games.
- **Turnovers** (`harness seasons`): a new line for interceptions, fumbles (`TeamStats::fumbles`, every fumble kept or lost, kicks included) and fumbles lost per team-game. Over 48 runs: INT 0.89, fumbles 1.10, lost 0.45 (41%), giveaways 1.35 (NFL, roughly: 0.75–0.85, 1.0–1.2, 0.45–0.5, 45–50%, 1.25–1.35). Balanced; interceptions run a little high. The box score shows fumbles–lost.
- **Score bug:** under each abbreviation, the record coming in (from week 2), or the seed and record in the playoffs.
- **Box score:** the teams' abbreviations are in the colors they wore, as on the score bug.
- **Watching other games:** watching another team's game in a week you don't play (a playoff round you're out of) used to finish the week at the final, simming the rest. Now it goes back to the week, with "Sim the rest of the week" beside it, so you can watch the others too.
- **New-run settings** (`LeagueConfig::sized`, title screen): 8, 12 or 16 teams (divisions of 4; a 4-team playoff, 8 from 16 teams with a quarterfinal round), a draft of 4, 6, 9, 12 or 15 rounds, injuries, and fatigue and rotation (`Run::fatigue`; off, nobody tires and starters play every snap). The draft pool scales with the picks (`team::prospects`), so a pick's quality stays about the same; the standard league (12 teams, 9 rounds) is unchanged. OVR's scale stays set on the standard league. Playoff rounds are named from the final back (`season::round_label`).

### Phase 8 playtest fixes, round 6 (the UI pass)

- **Plays of the week and the season** (`sim::saved`, `Run::plays`). When `GameConfig::highlights` is on (every league game), each play's setup is captured before `Play::new`. The play is rated after it finishes: 0.5 a yard, 20 for a touchdown, 6 for a field goal or safety, 18 for a takeaway, 8 for a sack, 5 for each broken tackle or escape. Late, close plays count more: ×1.5 in the 4th quarter within 8 points, ×1.4 for a play that ties the game or changes the lead, ×1.25 inside two minutes (round 8 trims these to ×1.25, ×1.2 and ×1.1). Each game keeps its top 3 (`KEEP`), the week keeps its top 5 and the season its top 10. A saved play is its setup (`SavedSetup`: scalars plus the players' profiles as base64 f32s), seed and index, about 12 KB in JSON. It replays exactly, so there are no stored frames and no highlight reels. The cost is about 3% of sim time; results are unchanged. They show on the Week tab and under Awards, and play in a clip viewer (`Plays.svelte`, wasm `Clip`) with cameras, speeds and "Play them all".
- **Fantasy-style points** (`stats::OFFENSE_POINTS`, `DEFENSE_POINTS`, `KICKER_POINTS`): a Pts column in the stats tables, "Points" leader cards, and the players of the week. The awards use the same tables.
- **Position changes** (`Run::set_position`, `player::parse_label`): on your team, a player's card shows his OVR at every position, and a click moves him there: WR to RB, OT to OG, DE to DT. He leaves any hand-set depth order.
- **Tabs split up:** the old League tab is now Standings (with the playoff bracket), Schedule (filter by any team, records going in, winners highlighted), Stats (a starters-only filter, Pts) and Awards. The News page is gone.
- **Player card:** a jersey in team colors, a radar of his key ratings' percentiles at his position, key ratings as bars with grades, strengths and weaknesses, moves as chips, OVR by position, and every rating folded away.
- **Draft:** compact cards; needs listed one reason per line; "Watch to my pick" makes one CPU pick every 1–3 s, and you can stop it; afterward, every pick in order or by team.
- **Roster:** one header strip, no List view, the nickel shown as a dashed sub (the base defense is 11), special teams in the offense's open corner, and injured players with a red frame and an OUT badge.
- **Training:** short text with the explanations on hover, one-line sliders, and intensity hidden when injuries and fatigue are both off. `Run::start_week` then forces Normal, since intensity only trades growth for those two.
- **Week and Results:** a standings-style division table, leaders with positions, no ratings in the schedule list, and less explanatory text. Results opens any game's box score before Continue.
- **Elsewhere:** team abbreviations are shown everywhere as bold tags in team colors (`TeamTag`), and the title screen has "Clear all" for saved runs.

### Phase 8 playtest fixes, round 7

- **Kick units play the starters** (`Squad::take`): kick units fill from the back of the depth chart, and that put a backup kicker or punter on kicks whenever the roster held two. Now the kicker and the punter (who holds) are always the starters. Nobody plays twice on one unit: the named returner returns, the other kickoff returner is the next man back, and the rest skip anyone already on. Before this, both kickoff returners were the named returner (the same number twice), and a returner at the back of the chart could be on twice.
- **A throw as he's hit** (`Play::interact`): a QB tackled on the tick his throwing motion ended still threw. The ball came out with the tackle already under way, so when he landed the play ended as a run with nobody holding the ball ("? runs for −7"). Now a throw already in its motion still comes out (`HIT_AS_HE_THROWS` already widens it), the two players land, and the play goes on without them. A QB going down sees no more pressure. A ball fumbled out of bounds says so, naming the last man to have it.
- **Backs see the edge** (`agents::lane`): each lane also credits the open ground straight upfield of where it runs out (`TURN_UP` 0.5 a yard, `TURN_UP_SAMPLES` up to 1 s, after a 0.15 s cut). Open grass wide now beats a crease straight ahead that's about to close. YPC is unchanged (4.3).
- **Nobody runs out of the field** (`agents::in_field`): any goal but the ball carrier's that lies past a sideline or end line pulls up 0.5 yd inside it. This covers deep men over a route into the end zone and pursuit angles on a ball sailing out.
- **Curls and comebacks** (`passing::lane_threat`): the solver had every defender break on a throw at full speed 0.3 s after it, so a defender sitting five yards off a settled curl "got there" on any throw. At the catch point he now carries on until he reacts, then turns and runs at the ball from at least `BREAK_START` (0.75) of his top speed, speeding up at his `accel`. In the lane he's still assumed flat out. The QB's bars rose 0.2 yd to match (`OPEN_EARLY` 1.5, `OPEN_LATE` 0.2, `OPEN_PRESSURED` −0.1, `OPEN_DESPERATE` −0.6). Per 20,000 plays, curls are targeted 384 times (was 212, 76% complete), and comebacks 117 times at 58% (was 45 at 31%). Without the floor, interceptions went to 4.2% and sacks to 2%: a defender standing still in zone is about to move anyway.
- **Goal-line coverage** (`defense::compressed`, `coverage::END_SQUEEZE`): near the goal line, deep zones and safeties stay `DEEP_ROOM` (4 yd) inside the end line. Underneath zones and corners' cushions shrink with the room behind the line, at full depth from 20 yards of it. A deep defender's cushion is at most half the room his receiver has left, so he plays the end zone instead of the back of it.
- **Red zone stats** (`TeamStats::red_zone_*`, harness `seasons`): drives with a snap inside the 20, and how many ended in a touchdown or any score. Over 8 runs: 3.1 trips a team-game, 65% touchdowns (NFL about 55–60%), 82% scored (about 85%). Touchdowns run a little high; part of the gap is going for it on 4th and goal.
- **Strip sacks count** (`saved::rating`): a strip sack is a sack and a takeaway. A takeaway in the red zone adds `POINTS_OFF` (10). A takeaway late and close from a team behind or tied counts like a lead change (×1.4, now ×1.2). A game-saving strip sack now outrates a 45-yard run.
- Bands after all of it (8 runs): 22.7 points, 3rd down 40.6%, comp 66.9%, Y/A 6.96, INT 2.2%, sack 7.2%, YPC 4.29.
- **Season length and playoff field** (`LeagueConfig::custom`, `GAME_OPTIONS`, `PLAYOFF_OPTIONS`): a new run picks the number of games (6–20) and playoff teams (2, 4 or 8, fewer than the league), next to its size. The standard choices are unchanged: a full round robin plus a second meeting with each division rival, and 4 playoff teams (8 from 16). The schedule repeats that block of weeks and cuts it at the chosen length, so every team plays every week.
- **Season gains** (`Player::start`, `Player::season_gains`): every player keeps the ratings he started with (only practice changes them). His card shows a Practice row (OVR then and now, each rating that grew, moves learned), green ends on the key-rating bars, and a gain column in All ratings. Saves from before this have no start, so their cards show no row.
- **The field** (`fieldTexture`, `scene::goalPost`): end zones in the home team's color with its name, its abbreviation in a midfield circle, arrows by the yard numbers pointing to the nearer goal, and goal posts on the end lines.
- **One component for each shared view.** `ScoreBug` (live games and the plays viewer), `GameLine` (every schedule, results and around-the-league row: team tags in the colors worn, records, scores, the winner marked), `PlayItem` (every reel and plays-of-the-week list) and `statcols` (the stat columns the season tables and box scores share). Team abbreviations in the play-by-play and box scores are team tags in team colors. The box score gains a red-zone row and fantasy points. The week screen's schedule starts at last week's result. Around the league shows records, and the playoff scorebug shows "#seed · W-L".

### Phase 8 playtest fixes, round 8

- **Line builds have their own OVR** (`ratings::weights`, `slot`): tackles weigh pass blocking, footwork and agility; guards run blocking, power and anchor; centers protection awareness and blocking in space; ends finesse, bend and get-off; tackles inside power, shedding and holding the point. Each build has its own percentile scale, so a guard's 70 and a tackle's 70 mean the same rank. Generation follows (a player's quality moves the attributes his build's OVR uses). Training a line focuses every build's attributes.
- **Body fit counts in OVR** (`ratings::body_fit`, `body_weight`): height and weight within 2 in and 15 lb of the position's (build's) mean are free; past that each costs up to half the fit, all of it 8 in or 60 lb further out. The fit weighs 3 at OL and DL, 1.5 at TE and LB, 1 at RB, WR, CB and S, 0.5 at QB, 0 at K and P (against attribute weights of 10 to 16). A receiver's body at tackle costs him about 10 OVR, so the "OVR by position" chips mean something.
- **Natural position** (`Player::natural`, `move_to`): a moved player remembers where he came in; the card shows "(natural WR)" until he's moved back.
- **Head counts on the roster page** (`HeadCount`, wasm `needs`): each position group shows its players against what the roster wants, as the draft does (red short, green over).
- **Home and away** (`schedule::generate`): home/away alternated by each game's place in the whole schedule, and the circle method always puts its fixed team first with an even number of games a week, so one team was home every week. Now home goes to whichever team has hosted less; on a tie a rematch goes to the team that was away last time. Every team's home and away games are within two (a test runs five league shapes).
- **Plays of the week weigh the clutch less** (`saved`): `CLOSE` 1.25, `LEAD_CHANGE` 1.2, `TWO_MINUTE` 1.1 (were 1.5, 1.4 and 1.25), so the most a late play gains is ×1.65, not ×2.6. A game-saving strip sack still outrates a 45-yard run.
- **The checkdown waits** (`qb::BACK_WAIT`): on a pass that isn't a screen, the QB won't throw to a back in his normal reads until he's held the ball 0.9 s past his first read, unless he's pressured, hot, or late. A glance at the back moves the read on.
- **Goal-line defense subs in sooner** (`calling::GOAL_LINE*`): inside the 3 (was the 2), weight 2.2 (was 1.2), and more of it against 11 and 10 personnel (0.6 and 0.2 of that).
- **Shoves don't launch defenders** (`play::FLOORED_STOP`, `duel::SHOVE`): a floored player has no top speed and brakes at 1.6× his acceleration (he braked at 0.35×, so a shove carried him about 6 yards after it ended). The shove is 4.5 yd/s (was 5.5).
- **More plays.** Pass concepts Switch (slot wheel under an outside slant), Corner-Post, Seattle (hitch-seam), Corner-Wheel (the back's wheel under a corner) and Y-Corner; runs Duo Off-Guard, Draw Off-Guard and Wide Zone Read. They go at the end of the lists, since saved plays name concepts by index. Coverages Tampa 2 (the middle linebacker runs the deep middle, `TAMPA_MIDDLE`) and Fire Zone (three deep, the weak-side end drops to the weak curl-flat, five rush). Corner and wheel routes already existed; corners are thrown about 70 times per 20,000 plays and wheels mainly come from Post-Wheel and now Switch and Corner-Wheel.
- **Field colors toned down** (`fieldTexture`): the end zones and the midfield logo mix the home colors toward the turf (`TONE_ENDZONE` 0.4, `TONE_LOGO` 0.3, the logo at 55% over the grass), so players in those colors stand out.
- **Audio** (`lib/audio.ts`): the music and the scoring sting are gone. Menus have sounds for every control (a tick, a chime for primary actions, a tab switch, a toggle, a card opening and closing), wired once in `App`. The crowd is the home team's: louder at rest with the home defense on the field, more on 3rd and 4th down (mostly on defense) and in a close 4th quarter; it roars for home big plays and long gains, and hushes, with a small visiting cheer, for the opponent's (`mood`, `react`, `hear`, shared by the live game and the plays viewer).
- `world`'s replay test rebuilt plays from the setup `Play::new` had already adjusted (it features receivers), which only matched by luck; it now rebuilds from the setup the game saves for highlights, over 40 plays of three seeds.
- Bands after all of it (8 runs): 22.8 points, 3rd down 38.6%, comp 64.6%, Y/A 7.06, INT 2.2%, sack 7.9%, YPC 4.22.

### Phase 8 playtest fixes, round 9

- **The pocket, rebuilt** (`qb`, measured by `harness pocket`, which runs the same plays with every passer's pocket ratings low, average and high). Before, better pocket ratings meant *more* sacks (5.4% → 12.8%) and fewer yards: COMPOSURE set how close the rush could get before he threw, and a calm passer let it get inside his own throwing motion; POCKET PRESENCE and IMPROVISATION did almost nothing because the QB left the tackle box on 3% of dropbacks. Now:
  - He reads a rusher beating his block as nearly free (`WIN_READ`) and slides away from rushers within `DRIFT_RANGE` (6 yd), range and step scaled by his feel (PKT, spread now ±50%).
  - Spots cost `MOVE_COST` a yard, so he doesn't wander for pressure that isn't real; once the rush is within `ESCAPE_AT` of his feel the box stops holding him and ground is cheap (`ESCAPE_COST`), with wide escapes out to 8.5 yd and the rush halfway there counted. An improviser leaves the box more readily.
  - Out of the box he's extending: `EXTEND` 2.5 s more (was 2.0), rolling toward the sideline (`ROLL_STEP`), throwing on the move to anyone open in front of him, and his receivers run a scramble drill (short routes go up, deep ones come back, all toward his side; `Route::extend_to`).
  - Every passer releases `PANIC` (0.03 s) beyond his throwing motion; a throw all but out when he's wrapped up still comes out (`duel::DELIVER`); inside the box with nobody catchable he can't throw it away (grounding), so he holds on and tries to escape.
  - COMPOSURE is now `nerves`: under fire a jumpy passer forces throws (`NERVES_FORCE`) and sees less of the field (`NERVES_VIEW`).
  - A rusher who reaches him can be slipped, more by a passer with feel (`duel::SLIP`). Scrambles are rarer (`SCRAMBLE_ODDS` 0.1).
  - Low / average / high pocket ratings: sacks 8.3 / 5.3 / 4.6%, yards per dropback 5.65 / 5.96 / 6.40, leaves the box 11 / 22 / 33%, time to throw 2.60 / 2.76 / 2.96 s.
- **Ball security**: average BSC 80 for backs (was 60), 65 for receivers and tight ends (50, 55). Fumbles stay in the NFL range (1.1 a team a game).
- **MVP favors passers** (`stats::MVP_PASSER` ×1.5 on a QB's offense score, as v1 did); a QB won 5 of 6 test seasons.
- **Trick plays** (`calling`): the flea flicker and halfback pass keep their small weight whatever memory or the deep tilt says (they were called more because they worked); the halfback pass's weight is 0.04 (was 0.08), only 30% of the secondary bites on its sweep (was 60%), and the back's throw spreads `TRICK_SPREAD` 1.2× more. It went from 11.6 Y/A, the best play in the book, to 8.3 (28% complete, boom or bust).
- **The crowd follows the play** (`audio.follow`, every tick): a runner past the line with room swells it, a deep ball in the air builds it, a rusher closing on the passer gets the defense's fans up, a takeaway return is all theirs; the home crowd sinks under a visitors' big play. Event reactions (the touchdown roar) land on top. The end-of-play "long gain" cheer is gone; the live layer does it as it happens.
- **Plays of the week and season count down** (`Plays.svelte`): "Play them all" and Next run from the last up to #1, and each list has a "Count down" button.
- Bands after all of it (8 runs): 24.6 points, 3rd down 40.9%, comp 65.7%, Y/A 7.29, INT 2.5%, sack 6.1%, YPC 4.27.

### Phase 8 playtest fixes, round 10

- **A shallower pocket, wider escapes** (`qb`). The QB had been bailing backward: 23% of average passers' dropbacks went 9+ yards deep (38% for the best). Spots past `SET_DEEP` (8 yd) cost `DEEP_COST` a yard, nothing goes past `DEEPEST` (9.5 yd), a drift backward only counts `DRIFT_BACK` of itself, and the moves he weighs are mostly sideways (out to 8.5 yd wide, at most 0.8 yd back). A rollout climbs toward `ROLL_DEPTH` (6 yd) instead of fading. 9+ yd deep is now 1–2% of dropbacks; deepest point 6.7 / 6.9 / 7.3 yd by pocket rating.
- **Throwing on the run costs** (`play::throw`): the spread grows `ON_THE_MOVE` 0.08 (was 0.05) per yd/s of the passer's speed, the TOR rating moves it, and twice that (`ACROSS_BODY`) throwing back across his body. Completions outside the pocket ~60% (were ~67%).
- **Accuracy recalibrated for the shallower pocket**: a shorter throw misses by less at the same angular spread, which pushed Y/A to 7.6. The placeholder spread is 0.040 rad (was 0.037) and THA's line scales with it (`lerp(0.0746, 0.02)`), so an average passer still matches it.
- **Practice spreads out** (`training`): a rating's gains shrink with what it has already gained this season (`SEASON_SOFT`), and the staff's plan (`staff_focus`) weighs every starter's room to grow, his slot's weight in team strength, and how far his group trails the team (`NEED`), choosing with diminishing returns for repeats. The human team starts with the staff choosing ("Staff picks", `TrainingPlan::auto`), refreshed every week until you pick a focus yourself.
- **Season gains on the roster page** (`team::gains`): team, offense, defense and each group's OVR now against the same players at their season-start ratings, in tenths.
- **Specialists** (`ratings::SPECIALIZE` 0.4): each player's key ratings spread around his quality (less their OVR-weighted mean, so OVR hardly moves). A star's key ratings now differ by ~0.9σ from each other (were ~0.6σ). OVR still predicts wins as well (r 0.35 vs 0.34 over 24 runs). The card's radar plots each key rating on a straight σ scale (the middle ring the position's average, +1σ and +2σ outside it) instead of percentile, which drew every star as a full polygon.
- **Watch a season without a team** (Title: "Watch a season without a team"; `Run` with no human): the draft is watched pick by pick or simmed; the week page shows a game of the week (best combined record, then team OVR) to watch, key moments, highlights or sim, every other game, league leaders and the whole standings; no depth chart or training tabs; a spectated season doesn't enter the hall of fame.
- **The live crowd sounds like voices** (`audio`): three groups of noise through open-vowel formants (`FORMANTS`, `FORMANT_Q`, `F2_LEVEL`) under a 1.8 kHz top cut, each swelling on its own slow random envelope (`BABBLE`, `BABBLE_HZ`). Energy above 2 kHz is 19% (the old single wide band was 58%: static).
- Bands after all of it (8 runs): 24.6 points, 3rd down 39.8%, comp 64.6%, Y/A 7.35, INT 2.5%, sack 7.7%, YPC 4.26. Pocket by rating: sacks 10.5 / 7.2 / 5.7%, yards per dropback 5.65 / 6.27 / 6.47.

### Phase 8 playtest fixes, round 11

- **Briefer big-play banners** (Watch): the banner (touchdown, takeaway, field goal...) is its own graphic now, up `BIG_MS` 1.6 s at 1× (was 4.2 s), shorter at higher speeds (wall time over the speed, at least `BIG_MIN_MS` 0.7 s), and fading out. The next snap clears it and the lower third.
- **A pregame open** (`Pregame.svelte`): before the kickoff, the matchup (records, team/offense/defense OVRs and their league ranks; a division game says so), then each team's card, away first: its three players to watch (the best healthy starters, one per group, with season lines once they have one, or their rank at the position) and its best unit with its league rank. 2.6 s, then 3.8 s a team card; a click moves on, Skip or Escape ends it, and the game waits for it.

### Phase 8 playtest fixes, round 12

- **Fair division schedules** (`schedule`): the old schedule repeated a block of weeks and cut it at the chosen length, so some rivals met twice and others once. Now, at every length, each team meets all its division rivals the same number of times (`division_meetings`, at least twice) and everyone else strictly fewer times. The rest of the games pair whole divisions, division weeks are spread out and the last week is always division games, and home and away are within one. A 6-game season is therefore all division games. Seasons already under way keep the schedule they started with.
- **32 teams** (`config`, `season`): two conferences of four divisions, 17 games and a 14-team playoff as the standard. Seven teams a conference (division winners, then wild cards), a bye for each top seed, reseeding every round, and the two conference champions in the final. Seeds are numbered by conference; the bracket shows the round's real matchups and who has a bye.
- **Deep plays** (`playbook`): ten routes (tunnel, skinny post, over, deep dig, deep out, deep comeback, post-corner, sluggo, out-and-up, hitch-and-go), 15 pass concepts and six runs (Buck Sweep, Power Sweep, Counter Sweep, Wide Draw, QB Counter, Counter Read). The back blocks on 13 of the 15 passes. Four are play action (`PassTrick::PlayAction`): the QB fakes for `PA_FAKE` and defenders may bite (`PA_BITE`). The deep ones have small weights, so the CPU mixes them in without lifting yards per attempt.
- **Green dog** (`agents::GREEN_DOG`): a man defender whose man stays in to block rushes, or robs the middle.
- **Screens, rebuilt** (`play`, `run_game`): the QB sets up and drops deep while the rush is let through, the center and guards slip out (`SCREEN_LEAD`) and hold near the line until the catch, and then lead the back. The throw comes at 2.0 s (was 1.8) with 2.8 linemen ahead of him; the QB can throw it away. A tunnel screen does the same for a receiver.
- **Names and looks** (`names`, `kit.ts`): 380 first and 777 last names, 77 cities, many more nicknames and color pairs. Each nickname has an emblem (20 drawn as single paths) and each team a uniform pattern (solid, stripe, twin, rim, sash, chevron, stars). `TeamLogo` shows the emblem on the title, week, standings and pregame screens and at midfield; the pattern is on the players' tops and the jersey on the player card.
- **Names in play summaries** (`league.ts::namedSummary`): roles were swapped for names one after another, so an initial could be taken for a role ("T. Blair. Joyce"). It is one pass now.
- Bands after all of it (8 runs): 24.0 points, 3rd down 39.8%, comp 63.9%, Y/A 7.41, INT 2.5%, sack 7.8%, YPC 4.14. Y/A sits near its 7.5 limit, as it did before.

### Phase 8 playtest fixes, round 13

- **Uniform patterns go round the body** (`kit.ts::kitCanvas`, `scene::setTeamKits`): they were on a player's top, which looked like a helmet. The top is plain now, and the side wears bands, trim, diagonals, a zigzag or stars. Most teams are solid: at most one in four has a pattern (`team::mostly_plain`, which also trims leagues saved with more).
- **Drafting from empty rosters** (`LeagueConfig::empty_rosters`, Title's "Empty rosters"): the players of the base rosters go in the pool and the draft runs 40 rounds longer, so the league's talent is the same. Every team is kept able to fill a base roster (`Run::draft_block`: no hoarding a position others still need, and the last picks fill what's missing; the screen says why a position is closed). CPU teams fill starting spots before the bench (`draft::BENCH`). `choose` weighs only the best at each position, and the draft screen reads the cards once (`draftPool`): a 32-team draft takes about 0.2 s.
- **Plays of the week** (`saved::rating`) show their points. The clutch counts for less (`CLOSE` 1.12, `LEAD_CHANGE` 1.12, `TWO_MINUTE` 1.05: ×1.32 at most, was ×1.65), moves for more (`ESCAPE` 7, was 5; `BROKE_FREE` 9), and long plays earn `PER_SECOND` for each second past `LONG_PLAY`.
- **Key moments** (`Rules::key_moments`): 3rd downs and the last two minutes are off by default; 4th down means going for it; field goals, missed extra points and onside kicks are in; made extra points, punts and kickoffs are out unless something big happens (a score, a turnover, a 40-yard return: `explosive_return`). Rules saved before this start over from the new defaults.
- **Points by category** (`categoryPoints`): a stats table's points count only its own category, so a quarterback's rushing points are his rushing. Totals (leaders, awards, players of the week) are as before.
- **Linemen's stats** (`player_stats::credit_blocks`): pass and run blocks and how many were lost within 2.5 s, pressures and sacks allowed (charged to the last lineman the rusher beat). A Blocking table shows them, and All-League picks two tackles, two guards and a center by `stats::block_score` instead of five linemen by OVR.
- **Awards** (`stats::awards`): each names a top five. The MVP list shows the score it's ranked by (`mvp_scores`: a passer's points × `MVP_PASSER`, plus `MVP_WIN` a team win), so the order makes sense. The Awards tab lists every week's Offensive and Defensive Players of the Week (`Run::weekly_honors`, from the box scores, so it covers weeks already played).
- **Receivers work open** (`qb::work_open`): the scramble drill only ran once the passer left the tackle box. Now, from 2.6 s after the snap with him still in the pocket, a receiver whose route is run moves 5 yards to the spot with the most room (better route runners need less of a reason) instead of standing covered. Against the same plays with nobody moving, he has more room 0.5 to 1.1 s later (about 0.3 yd). It happens on roughly one play in ten.
- **Accuracy recalibrated for it**: the extra targets pushed Y/A past 7.5, so throws spread about 4% more (placeholder 0.0415 rad, was 0.040; THA's line is `lerp(0.0774, 0.0208)`).

### Phase 8 playtest fixes, round 14

- **Sacks and interceptions** (`qb`): measured first. Time to throw was already on the short side (2.67 s against the NFL's 2.8), but sacks (7.3%) and interceptions (2.7%) ran high. A passer under pressure needs a more open man (`OPEN_PRESSURED` 0.05, was −0.1; `OPEN_DESPERATE` −0.2, was −0.6), and once he's late he throws it away 0.6 s on instead of 1.0 (`THROW_AWAY_LATE`). Interceptions are 2.4%, sacks about 7%.
- **The wheel** (`coverage::carry`, `playbook`): nobody ran with a back going deep once he passed the flat, so the two wheel concepts gained 40+ four times as often as the rest and made up 15 of 120 best plays of the season. An underneath zone defender now carries a back running past him, and those concepts read the post or corner first. They are 3 of 120 now.
- **More plays** (`playbook`, `formation`): five routes (whip, jerk, deep curl, leak, delay), 18 pass concepts and eight runs (69 passes and 35 runs in all), and two formations (Gun Bunch, Pistol Doubles). New kinds: boots and sprint-outs (`PassTrick::Boot`, `Rollout`), jet sweeps, fullback runs and the QB sneak (`RunCarrier`), which the CPU leans on with a yard or less to go (`calling::SNEAK`).
- **Exact OVRs** (`ratings::ovr_exact`, `team::ratings`): team, offense, defense and position OVRs are worked out in decimals and shown as integers, so ranks rarely tie, kickers and punters included. Backups count a little (`team::backups`: 4% of the QB number, 15% of RB, nothing for K and P).
- **Every snap is kept** (`sim::analytics::Snap`, `GameResult.snaps`): the call, situation, result, yards before and after contact or the catch, time to throw and where the ball was aimed, 21 bytes each. Games from before this have none.
- **Analytics tab** (`Analytics.svelte`, `lib/analytics.ts`, `PlayDiagram.svelte`): for a team's offense or defense or the whole league, by down, situation and coverage. Passing and rushing numbers (YBC, YAC, time to throw, depth of target, pressure, success...) with the league average and rank; every play called with its share, average and median yards; the same by passer, runner and receiver; the picked play drawn up (`analytics::Chalk`) with its results by coverage, down and formation; and charts of where the throws and runs went.
- **`harness concepts`**: how every concept does over league seasons, and which ones the best plays come from.

### Phase 8 playtest fixes, round 15

From a study of many full seasons. `harness targets` prints every number below beside its target.

- **Pass rush** (`play`, `trench`, `defense`, `calling`): the line slides to the best rusher, and backs and tight ends help by matchup (`BACK_COST`, `EDGE_HELP`, `EDGE_TE`). A mismatch counts for less the bigger it is (`trench::SOFT`). Five or more rush on a quarter of dropbacks (was a tenth): more Fire Zone (`FIRE_ZONE`), and Cover 1 usually sends its extra man (`COVER_1_BLITZ`). An offense whose passer is being hurried calls more quick passes, screens, draws and extra blockers, and he throws a little sooner (`Memory::heat`, `HEAT_PULL`, `HURRY_BAR`).
- **Backs** (`duel`, `trench`, `wear`, `ratings`): a blocked man's missed swipe is no longer first contact, run blocks hold longer (`RUN_DRIFT`; kicks keep the old value, `KICK_DRIFT`), and tackles finish sooner, so yards come before contact more and after it less. Backs split the snaps by plan (`BACK_SHARES`, more for a starter who's much better), in series. Their running ratings are pulled toward the average (`BACK_SPREAD`).
- **Outside runs and man coverage** (`run_game`, `coverage`, `agents`): the secondary reads wide runs, runs in man coverage and jet motion sooner. Cover 0's free safety is the last man against a run. Man defenders see breaks sooner (`EYES_ON_HIM`).
- **Running quarterbacks** (`qb`, `calling`, `ratings`): a passer runs when he sees clear ground past the line, by his legs and urge to; designed runs and options are called by how much of a runner he is (`calling::runner`); about one quarterback in ten is a true runner (`LEGS`).
- **Best plays** (`saved::rating`): touchdowns count less, long gains, 4th-down conversions, takeaways and close late plays more, and return yards count.
- **Stats and analytics**: yards before and after contact, scrambles and carries a game (Rushing); pass-rush snaps, win and double-team rates (Defense). Analytics has a pass-rush filter, tables by type of play and by coverage, shares of a team's carries and targets, and new numbers: blitz rate and yards against it, best rusher doubled, completions against man and zone, yards a scramble, inside, outside and jet runs, QB runs a game. A snap now keeps the number of rushers and whether the best was doubled; games from before have neither.

### Phase 8 playtest fixes, round 16

- **Pass-rush filter** (`Analytics.svelte`): rushers are only counted on dropbacks, so the filter dropped every run and the rushing numbers read "–". Runs are kept now; the filter only picks dropbacks.
- **QB runs slider** (`Tendencies::qb_run`, Training): the playbook can set how often designed QB runs and read options are called, on `calling::runner`'s scale. Until it's moved it follows the starting QB (wasm `teams().qb_runner`), as CPU teams always do. Older saves load with it unset.
- **Labels on the field** (`render/scene.ts`): the label, nameplate and callout textures were cached for the whole page and shared by every scene's renderer; after a few games some came up blank (role labels, JUKE and the like) until a reload. Each scene now draws its own (`Labels`) and frees them, and its WebGL context, when it closes. Callouts no longer share a material with a label, since they fade it.
- **Backs as receivers** (`play::EDGE_HELP` 1.2, was 2.0): round 15 kept backs in more (the edge help, more 5-man fronts, pressure calls with the back blocking) and tackles finish sooner, and backs' receiving yards fell. An end who outmatches his tackle now keeps the back in less: a check-release back still picks up a free rusher before he goes out. Measured over 8 league runs each (`harness targets`, which now reports who the passes go to): backs get 15.6% of targets (was 14.8%) for 27.2 yards a team-game (26.2), and sacks (6.7%) and pressures (20.5%) don't move. The NFL's backs get about 20%.
- **Best plays** (`saved::TOUCHDOWN` 16, was 8): a touchdown of 20 yards or so beats a takeaway in the open field again, and short scores make the list.

### Phase 8, round 17: the UI/UX overhaul

From a playtest and three reviews (style, clutter, UX). The look stays: felt, wood, cards, Barlow Condensed, OVR badges, the score bug. What changed is how many clicks a week takes, what each page leads with, and what the numbers mean. Only the second returner changes how games play out; the exhibition hash is unchanged (`b5f8192979722785`, native = WASM), and saves from before the round load (`SAVE_VERSION` stays 2).

- **The weekly loop** (`Hub.svelte`, `Run::last_week`): simming a week takes 1 click (was 3) and watching one 2 (was 4). Any game button runs practice first and stops only when a starter is hurt in it. The Results page is gone: a "Last week" strip on the Week page has the score, record, seed and its change, top play, practice and links. Standings show the seeds if the season ended today (`projected_seeds`). A failed save says so, with a Retry.
- **Navigation** (`App.svelte`): ten tabs became five (Week, Roster, Training, League, Stats), each opening where it was left, except Stats, which opens on Teams. `TeamPicker` (logo, tag, full name, by division, type to filter) replaces every team dropdown, and a tag shows its team's card on hover or focus (`TagCard`).
- **Standings, Schedule, Top plays, Awards** are pages of their own. The schedule is one team's season beside one week of the league.
- **Unit scores** (`league::units`): passing, rushing, their defenses and special teams, then offense, defense and overall, where 50 is average and 10 is one standard deviation, pulled toward 50 by games / (games + 3). They open Analytics (the yards-gained histogram went) and fill Stats → Teams, whose tabs are Summary, Offense, Defense, Special teams and Situational.
  - `harness units 9` (9 seasons of 32 teams), points a game for one deviation: pass offense 3.95, rush offense 1.50, pass defense 2.46, rush defense 1.41, special teams 1.29.
  - Weights (%), tuned from that. Passing: net yards a dropback 35, success 30, interceptions 15, touchdowns 10, sacks 5, 20+ yard plays 5. Rushing: success 35, yards a carry 35, fumbles lost 15, stuffed 10, 10+ yard runs 5. Special teams: field goals 30, punt net 25, kick returns 15, return fumbles 10, and 5 each for kick returns allowed, punt returns, PATs and blocks. Offense is 70/30 pass/rush; overall is 50 offense, 35 defense, 15 special teams. Overall goes with point differential at .93 (.90 on the starting weights), and the first half's score with the second half's points at .47.
  - `TeamStats` counts blocked kicks, return tries and return fumbles. Falling on an onside kick no longer counts as a kick return.
- **The game screen** (`Watch.svelte`): one speed control (0.5, 1, 1.5, 2, 8×; − and +; remembered), one camera button (C, or 1–3), a Sim menu, a settings menu, and Stats (S): Box, Plays and Reel in one 24rem panel that pauses the game. The box score puts each label between the teams' values, away team first. Simming to the final asks first.
- **Two kick returners** (`DepthChart::returner2`, `Squad::returner2`, `depth::returners`): KR1 also returns punts. Automatic takes the two best `return_score`s that aren't top starters; the second used to be whoever was last on the WR chart. All bands pass on seeds 1 and 9 (points 23.6/22.8, 3rd down 42.3/41.2%, comp 65.1/64.0%, Y/A 7.17/7.08, INT 2.3/2.5%, sacks 7.2/7.0%, YPC 4.37/4.27); kick returns average 21.9 yards.
- **Fullback and returners** (`Specials.svelte`): tables of the best candidates with the ratings the jobs use and who already starts. **Depth order** shows every group at once, with "Start" on each backup and arrows behind "Edit order".
- **Game plan** (`training::game_plan_advised`, `Run::week_plan`): the page says what it adds, which focus point it costs and what that point would have added, and whether the staff would. The switch is Off, On every week or Staff decides (a new run's default; old saves keep theirs).
  - `harness gameplan`, two sets of seeds, 576 team-seasons each way: on every week 50.9% wins, staff decides 50.6%, never 48.5% (each gap ± 0.8). Never game-planning ends 0.1 OVR better and wins less, and neither of the others beats the other, so the staff's rule stays.
- **Scouting** draws each tendency against the league's average; those a standard deviation or more away are gold and put in words, with the install that answers them.
- **Player card**: Key, Groups and All (1, 2, 3), remembered from player to player.
- **Style**: gold is for main actions and cream for what's picked. An OVR's color always means the rating (ranks are written out). Grade letters on cream have their own colors (`gradeInk`, at least 4.5:1) and muted text is lighter (5.4:1 on felt, was 4.0). Body type is Barlow Semi Condensed, bundled, in seven sizes with a 12px minimum. One `Dialog` for every window and one `Confirm` for whatever can't be undone, "Auto-draft the rest" included. "Key" in the top bar explains the OVR colors and every rating.
- **Left out**: draft difficulty (its own round), a wider restyle, undoing a draft pick, and 4th downs and 2-point tries in the special teams score (they're in Situational).

### Phase 8 playtest fixes, round 18

- **Sacks for a gain**: a passer brought down in the pocket who falls past the line is a scramble now, not a sack (`Play::down`).
- **Lost returns** (`EventKind::dropped`): a kickoff or punt the returner fumbles or muffs away is a fumble lost, so a turnover, for his team and for him. A muffed toss counts as his fumble too. Letting an onside kick get away still isn't one. The exhibition hash is unchanged.
- **Level records** (`Run::standings`): a division's teams are in the order that decides the division, its leader first; division tables go by seed, then that order.
- **The game screen**: Stats no longer pauses the game. "Back to live" shows only on a replay or a play from the reel; key moments used to count as clips, so it never left. The moves and blocks written over the field are off until turned on (settings, "Event text").
- **Team stats** no longer pins your team on top, only marks it, with each row numbered. Every `TeamPicker` is 19rem wide, so ‹ › stay put. Analytics has the team's record.
- **Draft results** mark who made the All-League teams once the season's over; by team, the best draft grade is first. Each team's draft has a letter grade (`draft::grades`): what its picks added to the team's OVR, as drafted, curved on the league. Over 6 runs each at 12 and 32 teams it's unrelated to the team's strength before the draft and tracks wins (correlation 0.33 and 0.55; A drafts won 58% and 64%, C drafts 45% and 42%).
- **Title**: a team is its name and OVR; saved runs and the hall of fame show the league's size (read from the save for older ones).
- **Less on each page**: explanations moved to tooltips, and detail that isn't needed weekly is folded away or a click further. Analytics opens on 7 passing and 7 rushing numbers ("Every number" for the other 20, the extra columns, the throw chart and the splits); Training scouting on the unusual tendencies ("Full report"); the week's other games and each team's best player are folded; leaders are three deep, top plays five. Gone: Next up on the Week page (it's in Schedule), and the rarer rows and columns of the box score, standings and team stats. Kept in sight: each position group's league rank on the roster, and a player's OVR by position on his card's Key view. The draft's clock says how many rounds there are ("Round 3 of 9"). Kick returners are scored on ball security in place of catching (which returns never used), and the fullback table shows pass blocking. The Week page lists the practice focus (what was practiced, once it's run: `PracticeReport::focus`). The title page has no tagline or debug viewer link (`?viewer=1` still opens it), and team stats' special teams view has no score column (the Summary view has it). The Week page has no "Sim + highlights" button; a game's highlight reel is still in its Stats panel, and the sim keeps the mode (`Watch::Highlights`). Analytics splits coverage into man and zone only (the filter, the table and a play's splits), not each coverage. It has no pass or run filter: passing and rushing are always both shown. The pass rush filter covers runs too: a run's snap now records how many the defense's call sent (`Play::sent`), kept apart from the players' pass-rush snaps. Runs in games from before that have no count, so the filter leaves them out. The players of the week (`PlayersOfWeek.svelte`) are on the Awards page, not Top plays. The playoff bracket is on the Schedule page, not Standings, with every team's record. The season-over page shows it too (`compact`: three letters a team when there are more than two rounds), with the last week's strip under it. Stat lines (`statLine`) go by position: his own job first, and passing, rushing or receiving worth under 15% of his best left out; the week page's leaders show only what they lead in.

### Phase 8 playtest fixes, round 19

How players win their matchups. The engine changed, so the exhibition hash did too, and top plays saved before the round no longer replay (they're left out of the list). Runs still load (`SAVE_VERSION` stays 2; ratings a save lacks are 0.5).

- **Awareness is "Break on ball"** (BRK, `Attr::Brk`): it only ever sped up a defender's reaction to a throw. It's out of the QB's OVR and the pass-offense install. The QB's weights now follow what each rating is worth on the field (`harness passer`): THA 5, DAC, THP and PKT 2, TCH, TOR, BLD, QKR and SPD 1. Processing (PRO) measured at nothing and is out.
- **Pass rush** (`play::SLIDE_*`, `BACK_COST`, `EDGE_*`, `trench::HELP_*`): every free blocker used to go to the best rusher, and a double all but erased him. Help now reads the rush with some error, costs more to travel, and leaves the rusher more of his gains (`harness rush`).
- **Coverage** (`coverage::MAN_LEAD`): a sharper mirror sits on breaks instead of overrunning them, and contested catches are harder (`passing::RIVAL_OFFENSE`). See `harness cover`.
- **Broken plays** (`coverage::plaster`): about 3 seconds in, or once the passer leaves the pocket, underneath zones take the nearest receiver man to man.
- **Scrambles** (`agents::SCRAMBLE_BLOCKED`, `ESCAPE_LANE`, `qb::ESCAPE_STYLE`): a passer counts blocked rushers as near threats, and the new style ESC decides whether he breaks outside or climbs the middle.
- **Contain and spy** (`QbWatch`, `Play::watch_quarterback`): called by how much of a runner the QB is and what he has run for, or by the "QB contain and spy" slider (`Tendencies::qb_watch`). `harness legs` measures both against a pocket and a mobile passer.
- **Sliding** (`slide`): a QB at least 3 yards past the line gives himself up ahead of a hit; how often comes from his trucking, stiff arm and weight. Small receivers do now and then, past the line to gain. No hit, so no fumble or injury. He won't when the play needs the yards.
- **Idle receivers** (`play::SPLIT_OUT`, `agents::leak_out`): a receiver split out on a max-protect call runs a route instead of standing there, and a back or tight end with nobody to block slips out as a checkdown.
- **Stuffed runs** (`trench::RUN_PUNCH_SPREAD`, `RUN_SPREAD`, `RUN_PHYS`, `defense::CROWD`, `IN_THE_BOX`): run blocks are sometimes lost at the snap, size counts for more, and the 4-3 and 5-2 crowd the line, with a safety in the box when one is high. A back met behind the line falls forward less.

### Phase 8 playtest fixes, round 20

Closing the gaps to the NFL that a large simulation showed, then the ratings behind the draft. The engine changed again: a new exhibition hash, and top plays saved before the round no longer replay. Runs still load (`SAVE_VERSION` stays 2).

- **Acceleration** (`trench::GET_OFF`, `Physical::push`): it counted at the snap and again in every contest. It is now half the edge off the snap, and a square root in the push. It's also in the DT's OVR, at a low weight.
- **Depth of target** (`playbook`, `qb::OPEN_*`, `SHOT_LOOK`, `DEEP_*`, `play::BOMB_*`): checks, swings, flats and screens sit behind the line, intermediate routes break deeper, and the passer peeks at a shot route early. Very long throws spread more.
- **Runs** (`trench::RUN_DRIFT`, `run_game::MAN_READ`): blockers move the line more, for more yards before contact.
- **Sacks** (`duel::DELIVER`): a wrapped-up passer gets the ball away less often.
- **Home field** (`GameConfig::home`, `game::visit`): the visitors react a little later and aim a little worse. The final is on a neutral field, and so is any game that doesn't set it.
- **Short field** (`game::dig_in`): the defense reads and sheds faster inside the 22, against too many red-zone touchdowns.
- **One OVR scale** (`team::rostered_qualities`): OVR ranked a player among his own position's players, so centers (half of them backups) read high. Every position now ranks against the same mix of starters and backups. Center OVR also leans more on pass blocking.
- **Changing position** (`ratings::untrained`, `body_weight`): a moved player lacks the skills his old position never practiced, and his size counts for more. A receiver at corner averages 48, was 65.
- **Base rosters** (`team::BASE`): two TEs (was three) and three safeties (was two, with no backup). Still 40.
- **Injuries** (`personnel`): a position with nobody left borrows a stand-in instead of using one player twice. The draft also takes a spare kicker over passing when nobody else fits.

Measured over 172 leagues of 32 teams (about 47,000 games). The table is from the 48 with no strategy test in them; NFL is 2023–25.

| | Before | After | NFL |
|---|---|---|---|
| Points per team | 21.9 | 22.3 | 22.6 |
| Yards per attempt | 6.87 | 6.89 | 7.06 |
| Sack % | 6.5 | 6.9 | 7.0 |
| Yards per carry | 3.94 | 4.33 | 4.33 |
| Home win % | 49.5 | 55.1 | 54.2 |
| Targets behind the line | 4.7% | 14.6% | 18.2% |
| Targets 20+ yards | 3.4% | 8.7% | 11.5% |
| Red-zone TD % | 65.1 | 59.9 | 55.5 |

Still off: yards per attempt, 20–29 yard throws, throwaways (2% against 4%), punts high and 4th-down tries low, returns, and records bunched too close to .500.

### Phase 8 playtest fixes, round 21

The rest of the gaps to the NFL from the round 20 simulation, except how the CPU drafts. The engine changed again, so top plays saved before the round no longer replay. Runs still load.

- **4th downs** (`ep`): the expected-points table is measured again (`harness ep`), a little more aggression, coaches take the points in range (`TAKE_POINTS`) and shy from long kicks (`LONG_FG_COST`).
- **Kicking** (`kicking::EFFORT_SPREAD`): kicks near a kicker's limit miss more.
- **Returns** (`trench::KICKOFF_DRIFT`, `PUNT_DRIFT`, `kicking::KICKOFF_REACT`): longer kick returns, shorter punt returns.
- **Pace** (`game::RUNOFF_NORMAL`, `HURRY_YARD`): fewer drives, and more teams try to score before the half.
- **Passing** (`qb::OPEN_EARLY`, `OPEN_DESPERATE`, `STICKS`, `BACK_WAIT`, `coverage::TRAIL_*`): tighter windows on the early reads, more balls thrown away, some deep routes break deeper, and more bubble and tunnel screens.
- **Red zone** (`game::DIG_IN_*`, `calling::CLOSE_IN`): fewer touchdown passes and more runs close in.
- **Ratings**: a rush counter now gains ground (`trench::COUNTER`), so Rush Plan does something; Gunslinger's effect is smaller and close to neutral; tight end OVR leans on speed and acceleration, which is what helped on the field.
- **Top plays** (`saved`): smaller late-game factors, yards count up to 80, and more for a pick-six, a long field goal, and a winning kick or takeaway (`CLUTCH`).

Measured over 24 leagues of 32 teams (6,528 games). NFL is 2023–25.

| | Before | After | NFL |
|---|---|---|---|
| Spread of win rates (SD) | 0.160 | 0.155 | .194 |
| Points per team | 22.3 | 21.6 | 22.6 |
| Yards per attempt | 6.89 | 7.21 | 7.06 |
| Interception % | 2.45 | 2.36 | 2.24 |
| Sack % | 6.9 | 7.1 | 6.97 |
| Yards per carry | 4.33 | 4.34 | 4.33 |
| Yards after catch | 4.96 | 5.19 | 5.22 |
| Targets behind the line % | 14.6 | 16.0 | 18.2 |
| Targets 20+ yards % | 8.7 | 11.0 | 11.5 |
| Red-zone TD % | 59.9 | 56.2 | 55.5 |
| Drives | 11.7 | 10.9 | 10.8 |
| Punts | 4.5 | 3.8 | 3.8 |
| 4th-down tries | 1.2 | 1.5 | 1.5 |
| Field goal tries | 2.0 | 1.9 | 2.0 |
| Throwaway % | 2.0 | 3.1 | 4.0 |
| Punt return yards | 13.6 | 10.5 | 9.9 |
| Kick return yards | 21.6 | 23.4 | 25.9 |

Still off: kick returns are short, throwaways and throws behind the line are low, deep balls complete a little too often, and the passer gets rid of it a little fast (2.44 s against 2.65). Records stay bunched closer to .500 than the NFL's on purpose: every team starts at equal strength (D9). Starting teams about 2.5 OVR apart (σ) gave 0.180, and was dropped. Tight end ratings now matter about as much as their OVR weight says.

### Phase 8 playtest fixes, round 22

Two lists from a playtest. The engine changed, so top plays saved before the round drop out of the lists (each play now says which engine it's from: `saved::ENGINE`). Runs still load.

**On the field**, each measured with the harness before and after:

- **Processing** (`qb::GLANCE_PROCESS`, `READ_PROCESS`): a σ was worth 0.02 points a game and is now worth 0.36. It counts in the QB's OVR, in place of BLD, the rating there worth least to a passer.
- **Corners** (`ratings::DB_REACH`, `mirror_time`, `passing::contested`; `harness cover`, `corners`): elite receivers gained 8.0–8.5 yards a target on elite corners in man, more than average receivers on average corners (7.5). Now it's 7.5, completions are down from 66% to 60%, and average matchups haven't moved. Over 24 seasons corners rated 82+ allowed a passer rating of 80 and 0.77 yards a coverage snap; those rated 60–68 about 92 and 0.97.
- **Coverage stats** (`play::arrive`, `player_stats`): every throw is charged to whoever covered its target: targets, catches, yards, touchdowns, interceptions, passer rating against. Yards saved against the position's usual count in the defense's points (`stats::DEFENSE_POINTS`), so in awards. Defensive Player of the Year over 60 seasons goes to 31 linemen, 17 safeties, 8 corners and 4 linebackers; without the coverage points it would be 49 linemen, 7 linebackers, 4 safeties and no corner.
- **Kicks** (`kicking`, `harness kicks`): hang time is out of the kicker's OVR (a kickoff starts when it's fielded) and a small part of the punter's. Short punts have backspin (`POOCH_CHECK`), so a σ of Coffin corner is worth 0.12 points a game (4 punts), from nothing. Return scores weigh ball security 25% (`depth::RETURN_WEIGHTS`), and careless returners fumble more.
- **Base or nickel** (`Tendencies::base`, `calling::BASE_PULL`): a slider for the personnel the offense leaves open. At its ends teams play base on 18% and 57% of snaps (60% against 12 personnel at the middle, 28% and 87% at the ends). The 4-3 had been worse than nickel against the run as well as the pass, because its linebackers crowded the line and were walled off. They now play deeper and spread over the gaps (`defense::BASE`): 0.35 fewer yards a carry than nickel, 0.4 more a dropback against three receivers (`harness fronts`).

**Told right**: a play's summary is built in the sim with the players' ids (`PlayRecord::text`), so names can't be mismatched from role labels, and each play says which team made it (`PlayRecord::by`) for banners, the reel and the plays of the week.

**Around the league**: the week page has every other game of the week (watch, key moments, or sim it alone: `Run::sim_game`, which the week then records) beside last week's scores, and the bracket through the playoffs. A team's hover card has its analytics rank.

**Stats**: teams by game (points, yards, first downs, plays, turnovers, possession, for and against) with the league's average on top of every table; a per-game panel on Analytics; throws by depth, both sides' personnel (filters, tables and split numbers), separation, drops, and a Coverage page for defenders.

**Remembered** (`lib/keep`): each page's tabs, filters, sorts, team and scroll, until another run is opened.

Bands over 12 runs: 21.4 points, 39.3% on 3rd down, 64.9% completions, 7.26 a throw, 2.3% intercepted, 7.2% sacked, 4.38 a carry.

### Phase 8 playtest fixes, round 23

A list from a playtest. The engine changed, so top plays saved before the round drop out of the lists (`saved::ENGINE` 2). Runs still load. The same seed gives other team names than before, as the lists are longer.

- **Leagues of any shape** (`config`, `schedule::fitted_weeks`): any even number of teams from 4 to 40, 4 to 30 games, a bracket of any size (even with two conferences) and 1 to 20 draft rounds. Each of the last three is on Auto unless it's picked, and Auto follows the number of teams: everyone once and division rivals twice, or 17 games from 18 teams; 2, 4, 8, 12 or 14 in the playoffs; byes for the best seeds when the field isn't a power of two. Divisions have 4 teams, and the first few 6 when the teams don't divide (14 teams: 6, 4, 4). Shapes the old rotation doesn't fit are paired week by week at the lowest cost: nobody twice before they must, rivals more often (`RIVAL`), home and away even.
- **Awards** (`stats::awards`): Offensive Player of the Year goes to the best offensive season, the MVP's included (he was left out). Quarterbacks score the most points and would win 65–77% of them, so theirs count 0.85 times (`OPOY_PASSER`): skill players win 54% in 12-team leagues and 85% in 32-team ones (`harness awards`, 48 and 20 seasons). All-League grows with the league (`stats::all_league_teams`): one team up to 16 teams, two up to 28, three from 30. Finished seasons keep the awards they were given.
- **Playbook** (`playbook`): 17 new passes (China, Mesh Wheel, Dig-Cross, Double Moves, PA Sluggo, Sprint Comeback and others) and 11 new runs (Duo Off-Tackle, Pin and Pull, Power Read, QB Iso, FB Belly and others), for 86 and 46.
- **Coverages** (`playbook::Coverage`, `defense`, `calling::look`): seven more, for 16. Net yards a dropback over 4 seasons of 32 teams: Cover 1 Bracket 5.5 (two on the best receiver: `defense::BRACKET`), Cover 2 Fire 5.5 (9.3% sacked), Cover 8 5.9, Cover 2 Invert 6.0, Safety Blitz 6.0, Cover 3 Cloud 6.7, Drop 8 6.7 (1.5% sacked, mostly on long downs). A safety blitz with zone behind it gave up 8.3, so it's man.
- **Saved runs and the hall of fame** (`screens/Saves.svelte`, `lib/store.ts`): a full list of each with the date last played, sorted by any column, and filtered by team or seed, result and league size; what's shown can be deleted at once. The title screen keeps the 4 latest runs and the 4 best seasons.
- **Top plays** shows all 10 of the week and the season (`season::WEEK_PLAYS`).
- **Names and looks** (`names`, `kit.ts`): 138 cities (from 77) and 163 nicknames (from 87), with four new emblems: jaws, skull, leaf and sting.

Bands over 12 runs: 21.3 points, 39.4% on 3rd down, 65.0% completions, 7.28 a throw, 2.4% intercepted, 6.8% sacked, 4.33 a carry.

### Phase 8 playtest fixes, round 24

**Commentary** (`web/src/lib/booth/`). AI Michaels calls the plays and Claude Collinsworth explains them, as they happen, in games and over the top plays. It's all phrases and rules in TypeScript, with no model writing anything and no server. It reads what the screen reads, and every number comes from the league or the box score.

- **Nothing waits for them.** The sim is a little ahead of the screen, so the booth is told how the play coming up ends, and the next (`Broadcast::ahead`), and works its talk around the big ones (`booth`). A full game is 15–20 minutes, the same as without them. What's said before a snap is written before its result is looked at.
- **Nobody is cut off for an ordinary play.** Collinsworth starts only what will fit before the next play that matters, as far ahead as the booth can see (two plays). Michaels finishes his sentence, and a call that can't wait for that is let go. A story that was interrupted is picked up by name ("Back to Moreno."), and a point about a play that's gone by is dropped. About one cut-off in ten games. A quarterback who scrambles and then throws is called as a pass, and a lost ball by who lost it, not who fell on it (`resultOf`). How a play came out is always said, if it has to wait for Michaels' own sentence. He calls the play that wins a game (`clinch`), and Collinsworth's longer lines rest for eight games after they're used (`PhraseBook.recent`, saved in the browser).
- **Play by play** (`calls`): a few words, timed to land with the play. The quarterback's name while he looks, tackles broken as they're broken, who made the stop, and the place he got to ("into the red zone") as often as the yards. The clock at the marks people look up for, and through a hurry-up. A score is always given by the next play, with one-, two- and three-possession games. Down and distance come up on about one play in twelve.
- **Running counts** (`tags`): catches and yards, rushing, sacks, tackles for loss and passes broken up, by Michaels, never attempts.
- **Stories** (`threads`): up to four are picked before the kickoff (a matchup, a streak, a milestone), followed through the game and closed at the end, or dropped if the player is hurt. Before every game there's a line (`odds`: the spread, or a pick'em, and the total, from the OVRs, the venue and what both sides score and allow), and Collinsworth takes a side of it. His record is kept between games.
- **Names** (`names`): a player has his whole name the first time, sometimes with his position, and his last name after that (a quarterback right away). Two with the same last name keep their whole ones once both have come up. Whoever did it is named once: a touchdown's shout has his name only if nobody has said it on the play (`Beat.or`).
- **Analysis** (`color`, `insights`): scored ideas, of which the best is said if it clears a bar that drops as he's quiet: who was beaten, a mismatch, coverage, patterns he's seen in this game, guesses held to afterwards, 4th-down advice in coach mode, and banter. A number isn't given twice about the same player or team (`Booth.figures`), a template isn't used twice in a game, and what he thinks of a player's day holds for a while (`Idea.tone`).
- **Analytics** (`lab`): the league's tracking outfit, Next Snap Stats. The chance a throw had (fitted to 1,400 simulated ones), separation, top speed, yards after contact, each team's and starter's season with its rank, and the chance of winning. That one was fitted to 4,000 games: up 13 at the half is about 85%, and where the ball is counts.
- **Halftime** (`segments`, `adjustments` in `threads`): what decided the first half, the number that shows it and its best player, then what Collinsworth would change for each side. He holds them to it in the second half, and points out what they did change (runs, blitzes, man or zone, pressure).
- **Coaching** (`coach`): punts and field goals that gave points away by the sim's own 4th-down numbers (`Game::fourth_values`, sent with each play), 2-point tries, draws on 3rd and long, sitting on a lead too soon, a kick that leaves it the same number of scores.
- **Craft** (`craft`): flea flickers, halfback passes, fakes and jet sweeps, where a quarterback's throws land (on target, behind, high), and blocking: who hasn't been beaten all day, who keeps getting beaten, how much of its blocks a line wins. Before the game they go through who's out and who takes his place, and a new quarterback is announced when he comes in.
- **Quiet moments** (`topics`): a player well above or below his season average, scoring streaks, success rate and other numbers, draft steals and busts (against everybody taken at his position), draft grades next to records, the rest of the league, the crowd, and the two of them. Their own playing days are invented, and stay the same: the facts are at the top of the file.
- **Key moments** (`segments`): mostly Michaels, with the score after it changes. Collinsworth has a few short remarks a game, on why a play worked (or a decision didn't), at least `KEY_APART` seconds apart. About 3–6 minutes.
- **Top plays** (`replays`): each clip has its number and its teams, its call and a last word. The last word says why the play is on the list (`whyBest`: how far, how unlikely, what it did to the score). The next one waits for that up to 6 s.
- **Endings and milestones** (`segments`, `threads`): the title game has its own sign-off (the losing side, the trophy, the champions). A season milestone a player is close to is mentioned early, then called when he gets there.
- **Voices** (`voice`): the browser's own speech, with the crowd dropping under it. Each sentence has its own pitch, raised by energy. Only British voices are offered, or lifelike ones where there are any (Edge), or any English one if there's neither. If nothing else is as good, the two share a voice at different pitches. Voices marked online are read by the browser's maker, which is sent the text of the lines. ⚙ has voice, captions or off, captions with the voices or not, and which voices.
- Tried and dropped: natural voices run on the player's computer (a 400 MB download).
- `node web/scripts/booth.mjs` prints a transcript without a browser (`full`, `key` or `top`), and CI fails on broken, overlong or repeated lines, a wrong score, or a play that didn't end as the booth was told.

Above 2× they're silent. The highlight reel has no commentary.

**Crowd** (`audio`): it rises with the stakes (`stakes`: 3rd and 4th down, the red zone, the two-minute drill, a close fourth quarter), loudest when the visitors have the ball, with more and more people talking on top of the first lot. It buzzes for a while after a big play. By playtest request there's no filtered noise in it (static, however it's filtered), and nobody shouts (one person yelling is all the ear hears). `crowd.ts` makes two loops of people talking, a calm one and a livelier, quicker one, each voice with its own pitch, vowels and timing, in a worker (about two seconds).

**Onside kicks** (`onside_wanted`): only in the 4th quarter, trailing within reach, and only once kicking deep and getting a stop would leave too little time. 26 in 300 games (67 before).

**Week page and game bar.** Games around the league wrap instead of running out of their box. In a game, mute is next to ⚙, one click away.

Phases 2–4 are where most of the gameplay risk lives. Each ends with a playtest of watched highlights, not just metrics. Phase 6 can run in parallel with phases 2–5, since the league layer only needs the sim's input/output contract.
