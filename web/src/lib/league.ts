// The league run as the screens use it: types for the JSON the WASM
// `League` hands out, and a `Session` that owns the run, caches the views
// that only change between weeks, and saves after every change.

import { Broadcast, Clip, League, focusInfo, installInfo, pointsInfo, ratingInfo, tierInfo } from "../wasm/fm_sim";
import { createSubscriber } from "svelte/reactivity";
import type { Kit, Pattern } from "./kit";
import { FINISHED, saveRun, type RunSlot } from "./store";

export { Broadcast, Clip, League };

export type Stage = "Draft" | "Regular" | "Playoffs" | "Done";

export type State = {
  stage: Stage;
  week: number;
  weeks: number;
  label: string;
  human: number | null;
  injuries: boolean;
  fatigue: boolean;
  teams: number;
  draftRounds: number;
  playoffTeams: number;
  /** 1 (none) or 2, each with its own divisions and playoff bracket. */
  conferences: number;
  /** Each playoff round's name, first to last. */
  roundLabels: string[];
  /** The playoff round being played, in the playoffs. */
  playoffRound: number | null;
  /** Seeded teams not beaten yet. */
  alive: number[];
  onClock: number | null;
  round: number;
  pick: number;
  champion: number | null;
  /** One conference's seeds, best first, then the other's. */
  seeds: number[];
  /** The seeds if the season ended today (the real ones once they're set), in the same order. */
  projected: number[];
  news: string[];
};

export type Tendencies = {
  pass: number;
  deep: number;
  outside: number;
  heavy: number;
  /** Base personnel rather than nickel, when the offense's leaves the choice. */
  base: number;
  blitz: number;
  man: number;
  two_high: number;
  /** How much the QB's designed runs and read options are called (0–1, on the scale of `qb_runner`); null: by the QB. */
  qb_run: number | null;
  /** How often the defense contains or spies the QB (0–1); null: by the QB it faces (`qb_watched`) and what he runs for. */
  qb_watch: number | null;
};

/** A team's OVRs: overall, offense, defense, and each group's starters (and slightly the backups).
 * They have decimals, to rank teams by; `Ovr` shows them rounded. */
export type TeamRatings = { overall: number; offense: number; defense: number; groups: [string, number][] };

/** What the season's practice has added to each of those OVRs (unrounded, tenths). */
export type TeamGains = { overall: number; offense: number; defense: number; groups: [string, number][] };

export type Team = {
  id: number;
  name: string;
  abbr: string;
  colors: [string, string];
  pattern: Pattern;
  emblem: string;
  division: number;
  strategy: string;
  tendencies: Tendencies;
  /** 4th-down and 2-point aggressiveness, 0–1. */
  aggression: number;
  /** How much of a runner the starting QB is (0–1, about 0.2 for an average one): what QB runs are called by unless the playbook sets them. */
  qb_runner: number;
  /** How often a defense left to itself contains or spies this team's QB (0–1). */
  qb_watched: number;
  strength: number;
  ovr: TeamRatings;
  gains: TeamGains;
  record: [number, number, number] | null;
};

export type Rating = { attr: string; name: string; group: string; style: boolean; rating: number; grade: string };

export type PlayerLine = Record<string, number> & { id: number; games: number };

export type PlayerView = {
  id: number;
  name: string;
  number: number;
  position: string;
  group: string;
  height: number;
  weight: number;
  ovr: number;
  /** OVR percentile among rostered players at his position. */
  pct: number;
  team: number | null;
  rookie: boolean;
  drafted: { round: number; pick: number; team: number } | null;
  out: number;
  moves: string[];
  /** The position he came in at, once he's been moved off it. */
  natural?: string | null;
  /** The ratings that matter most at his position. */
  key: string[];
  ratings: Rating[];
  percentiles?: { ovr: number; ratings: { attr: string; pct: number }[] };
  /** Each card group's grade and percentile on the ratings that count at his position (`key`: his OVR uses some). */
  sections?: { group: string; key: boolean; grade: string; pct: number }[];
  /** A ball carrier's unlockable moves: [rating, needed, his] for each requirement. */
  moveList?: { name: string; has: boolean; about: string; needs: [string, number, number][] }[];
  /** The season's practice: his OVR at the start, each rating's gain (0–100 scale) and the moves he learned. Null for saves that didn't keep his start. */
  gains?: { ovr: number; ratings: { attr: string; gain: number }[]; moves: string[] } | null;
  season?: PlayerLine | null;
  postseason?: PlayerLine | null;
};

export type Pick = { round: number; overall: number; team: number; player: number };

/** A position's draft need: talent (starting slots below an average starter) plus depth (players short of `want`). */
export type Need = {
  position: string;
  score: number;
  talent: number;
  depth: number;
  have: number;
  want: number;
  cap: number;
  /** The starters' OVRs, best first, of `starting` slots; each below `bar` (an average starter) is weak. */
  starters: number[];
  starting: number;
  bar: number;
  below: number;
};

/** `pool`: ids, best first (their cards: `draftPool`). `blocked`: why you can't take a position now. */
export type DraftView = { pool: number[]; blocked: Record<string, string>; picks: Pick[]; order: number[]; rounds: number; suggestion: number | null; needs: Need[]; grades: DraftGrade[] };
/** A team's draft graded: the letter, and what its picks added to the team's OVR. */
export type DraftGrade = { team: number; grade: string; gain: number };

export type DepthView = {
  order: Record<string, number[]>;
  /** Starters at each position (the top of its order). */
  starters: Record<string, number>;
  manual: string[];
  fullback: number | null;
  /** The two kick returners (the first also returns punts): named, or the automatic picks. */
  returners: [number | null, number | null];
  namedReturners: [number | null, number | null];
  /** Everyone's return score by id, 0–100 (what automatic goes by). */
  returnScores: Record<string, number>;
};

/** The spots the lines' starters play. */
const SPOTS: Record<string, string[]> = { OL: ["LT", "LG", "C", "RG", "RT"], DL: ["DE", "DT", "DT", "DE"] };
/** The `k`th man's spot at a position: "QB", "WR2", "LG". */
export const spotLabel = (d: DepthView, pos: string, k: number) => SPOTS[pos]?.[k] ?? ((d.starters[pos] ?? 1) > 1 ? `${pos}${k + 1}` : pos);
/** The spot a player starts at, or "" for a backup. */
export function slotOf(d: DepthView, p: { id: number; group: string }): string {
  const k = (d.order[p.group] ?? []).indexOf(p.id);
  return k >= 0 && k < (d.starters[p.group] ?? 1) ? spotLabel(d, p.group, k) : "";
}

/**
 * The order that starts backup `id`: he trades places with the weakest
 * healthy starter he could replace (on a line, one of his own build if
 * there is one), or with an injured one.
 */
export function withStarter(d: DepthView, players: Map<number, PlayerView>, id: number): number[] {
  const p = players.get(id);
  if (!p) return [];
  const order = [...(d.order[p.group] ?? [])];
  const starters = order.slice(0, d.starters[p.group] ?? 1).map((x) => players.get(x)).filter((x): x is PlayerView => !!x);
  const alike = starters.filter((x) => x.position === p.position);
  const out = (alike.length ? alike : starters).sort((a, b) => Number(b.out > 0) - Number(a.out > 0) || a.ovr - b.ovr)[0];
  if (!out) return order;
  const [i, j] = [order.indexOf(id), order.indexOf(out.id)];
  [order[i], order[j]] = [order[j], order[i]];
  return order;
}

export type Install = "RunOffense" | "PassOffense" | "RunDefense" | "PassDefense" | "PassRush";
export type Intensity = "Light" | "Normal" | "Hard";
export type Focus = { position: string; attr: string };
/** `auto`: the staff picks the focus each week (`training::staff_focus`). */
/** `staff_game_plan`: and whether to game-plan (`training::game_plan_advised`). */
export type TrainingPlan = { focus: Focus[]; intensity: Intensity; game_plan: boolean; staff_game_plan?: boolean; auto?: boolean };
export type Scouting = {
  team: number;
  tendencies: Tendencies;
  /** [install, bonus to each drilled rating (0–1 scale), factor]. */
  installs: [Install, number, number][];
  /** What a game plan installs against them. */
  best: Install;
  /** The staff would game-plan, and whether for how late in the season it is. */
  advised: boolean;
  late: boolean;
  threats: [number, number][];
};
/** `plan` has the staff's choices made; `dropped`: the point a game plan costs [position, attr, what it adds a week to that rating]. */
export type TrainingView = { plan: TrainingPlan; points: number; dropped: [string, string, number] | null; prepared: Install | null; scouting: Scouting | null };

export type Standing = {
  team: number;
  division: number;
  wins: number;
  losses: number;
  ties: number;
  points_for: number;
  points_against: number;
  division_wins: number;
  division_losses: number;
  division_ties: number;
  /** The current run: "W3", "L1", "T1" ("" before a game). */
  streak: string;
};

export type TeamStats = Record<string, number> & { by_period: number[] };

export type Injury = { team: number; id: number; position: string; period: number; clock: number; weeks: number };

export type GameResult = {
  week: number;
  round: number | null;
  home: number;
  away: number;
  seed: number;
  score: [number, number];
  periods: number;
  stats: [TeamStats, TeamStats];
  players: [PlayerLine[], PlayerLine[]];
  injuries: Injury[];
};

/** One of a player's team's games (`League.gameLog`): his line, null if he didn't play (`hurt`: an earlier game's injury kept him out). `game` is its index in the results. */
export type LoggedGame = Omit<GameResult, "seed" | "stats" | "players" | "injuries"> & { game: number; line: PlayerLine | null; hurt: boolean };

export type Schedule = { divisions: number[][]; games: { week: number; home: number; away: number }[] };

export type Awards = {
  mvp: number | null;
  offensive_player: number | null;
  defensive_player: number | null;
  /** First team: [slot, id], by position. */
  all_league: [string, number][];
  /** Empty in a league too small for a second team (or a third): `stats::all_league_teams`. */
  second_team: [string, number][];
  third_team?: [string, number][];
  mvp_runners_up: number[];
  /** What the MVP race was ranked by, the winner's first (`stats::MVP_PASSER`, `MVP_WIN`). */
  mvp_scores: number[];
  /** And the Offensive Player of the Year's (`stats::OPOY_PASSER`); none in older seasons. */
  offensive_scores?: number[];
  offensive_runners_up: number[];
  defensive_runners_up: number[];
};

/** The All-League teams a league named (one to three), the first first. */
export const allLeagueTeams = (a: Awards | null): [string, number][][] => (a ? [a.all_league, a.second_team ?? [], a.third_team ?? []].filter((t) => t.length) : []);
export const TEAM_PLACES = ["1st team", "2nd team", "3rd team"] as const;

/** The three player awards, with their runners-up fields. */
export type PlayerAward = "mvp" | "offensive_player" | "defensive_player";
export const AWARD_LIST: [PlayerAward, "mvp_runners_up" | "offensive_runners_up" | "defensive_runners_up", string][] = [
  ["mvp", "mvp_runners_up", "Most Valuable Player"],
  ["offensive_player", "offensive_runners_up", "Offensive Player of the Year"],
  ["defensive_player", "defensive_runners_up", "Defensive Player of the Year"],
];

export type Growth = { id: number; ovr: [number, number]; attrs: [string, number][] };
export type PracticeReport = { /** What was practiced; absent in older saves. */ focus?: Focus[]; growth: Growth[]; moves: [number, string][]; hurt: number[] };
export type PendingWeek = {
  games: [number, number][];
  round: number | null;
  label: string;
  report: PracticeReport | null;
  /** Games played ahead of the rest (`League.simGame`), by their place in `games`. */
  shown: { game: number; score: [number, number]; periods: number }[];
  /** Starters hurt in practice, each with who replaces him. */
  startersHurt: [number, number | null][];
} | null;

/** Your last week (`Run::last_week`); a spectator's has no game, seeds or practice. */
export type LastWeek = {
  label: string;
  week: number;
  round: number | null;
  /** Your game's index (`League.game`); null on a bye. */
  game: number | null;
  /** Your seed had the season ended before the week, and after it; null: out of the playoffs. */
  seeds: [number | null, number | null];
  report: PracticeReport | null;
} | null;

/** A result without its stats (`League.scores`): week, playoff round, home, away, score, periods. */
export type Score = [number, number | null, number, number, [number, number], number];

/** The last week's best: league-wide [award, id, line], and each team's [team, id, line]. */
export type WeekHonors = { label: string; league: [string, number, PlayerLine][]; teams: [number, number, PlayerLine][] };

/** One of the league's saved plays (`League.plays`). */
export type SavedPlay = {
  i: number;
  week: number;
  round: number | null;
  label: string;
  home: number;
  away: number;
  /** The team that made the play. */
  team: number;
  /** One of the last week's best. */
  latest: boolean;
  /** How good it was to watch (`sim::saved::rating`), shown as its points. */
  rating: number;
  reason: string;
  record: PlayRecord;
};

/** One line of the play-by-play (`sim::game::PlayRecord`). */
export type PlayRecord = {
  index: number;
  period: number;
  clock: string;
  team: number;
  situation: string;
  play: string;
  /** What happened, by role ("WR2"); `text` has the players' ids for them, "{123}" ("" in older saves). */
  summary: string;
  text: string;
  /** The side that made the play (0 home), if either did: not always `team`, the one with the ball (on a kick, the kicking team). */
  by: number | null;
  score: [number, number];
  before: [number, number];
  kind: string;
  outcome: string;
  yards: number;
  turnover: boolean;
};

export type RatingInfo = { attr: string; abbr: string; name: string; group: string; style: boolean; about: string };
export type InstallInfo = { install: Install; label: string; attrs: string[] };

/** [name, number, position, team, OVR, OVR percentile] by player id. */
export type Names = Record<string, [string, number, string, number, number, number]>;

export const POSITIONS = ["QB", "RB", "WR", "TE", "OL", "DL", "LB", "CB", "S", "K", "P"] as const;
/** The serde names `setTraining` takes for each position. */
export const POSITION_KEYS: Record<string, string> = {
  QB: "Qb",
  RB: "Rb",
  WR: "Wr",
  TE: "Te",
  OL: "Ol",
  DL: "Dl",
  LB: "Lb",
  CB: "Cb",
  S: "S",
  K: "K",
  P: "P",
};

/**
 * `read()`, re-run whenever `rev` changes: `$derived(after(rev, () => ...))`
 * re-reads the run after each change (the run itself isn't reactive).
 */
export function after<T>(rev: number, read: () => T): T {
  void rev;
  return read();
}

/** Parses a WASM JSON reply; throws its `{"error"}`. */
export function parse<T>(json: string): T {
  const v = JSON.parse(json) as T | { error: string } | null;
  if (v && typeof v === "object" && "error" in v && typeof v.error === "string" && Object.keys(v).length === 1) {
    throw new Error(v.error);
  }
  return v as T;
}

let ratingCache: RatingInfo[] | null = null;
export function ratings(): RatingInfo[] {
  ratingCache ??= parse<RatingInfo[]>(ratingInfo());
  return ratingCache;
}

let focusCache: Record<string, string[]> | null = null;
/** The ratings worth a focus point at each position (as `setTraining` names them), best first. */
export function focusOptions(): Record<string, string[]> {
  focusCache ??= parse<Record<string, string[]>>(focusInfo());
  return focusCache;
}

let installCache: InstallInfo[] | null = null;
export function installs(): InstallInfo[] {
  installCache ??= parse<InstallInfo[]>(installInfo());
  return installCache;
}

/** A spectator's colors, where a run shows its team's (the nav, the save slot). */
export const SPECTATOR_COLORS: [string, string] = ["#d4a72c", "#0f1511"];

/** The two conferences' names, in a league that has them. */
export const CONFERENCES = ["Red", "Blue"] as const;

/**
 * A run in progress: the WASM league, its save slot, and the views that
 * change only when the run does (`refresh` after each change; whatever
 * read them on the page is redrawn).
 */
export class Session {
  private view: { state: State; teams: Team[]; names: Names };
  private redraw = () => {};
  private track = createSubscriber((update) => {
    this.redraw = update;
    return () => (this.redraw = () => {});
  });

  constructor(
    readonly league: League,
    readonly slot: number,
    readonly seed: number,
  ) {
    this.view = this.read();
  }

  private read() {
    return {
      state: parse<State>(this.league.state()),
      teams: parse<Team[]>(this.league.teams()),
      names: parse<Names>(this.league.names()),
    };
  }

  get state(): State {
    this.track();
    return this.view.state;
  }

  get teams(): Team[] {
    this.track();
    return this.view.teams;
  }

  get names(): Names {
    this.track();
    return this.view.names;
  }

  /** Watching a season without a team of your own. */
  get spectator(): boolean {
    return this.state.human === null;
  }

  /** Your team's id; −1 for a spectator, so it matches no team. */
  get human(): number {
    return this.state.human ?? -1;
  }

  /** Your team; `null` for a spectator. */
  get team(): Team | null {
    return this.teams[this.human] ?? null;
  }

  refresh() {
    this.view = this.read();
    this.redraw();
  }

  name(id: number): string {
    return this.names[String(id)]?.[0] ?? `#${id}`;
  }

  /** His OVR and its percentile at his position, if he's on a roster. */
  ovr(id: number): { ovr: number; pct: number } | null {
    const n = this.names[String(id)];
    return n ? { ovr: n[4], pct: n[5] } : null;
  }

  /** Whether two teams share a division. */
  divisional(a: number, b: number): boolean {
    return this.teams[a]?.division === this.teams[b]?.division;
  }

  /** A playoff team's seed in its conference; 0 for a team that isn't in. */
  seedOf(team: number): number {
    return this.seedIn(this.state.seeds, team);
  }

  /** Whether any game has been played: until then nobody has a seed. */
  get started(): boolean {
    return this.teams.some((t) => t.record?.some((n) => n > 0));
  }

  /** The same, if the season ended today (0 for everyone before the first game). */
  projectedSeed(team: number): number {
    if (!this.started) return 0;
    return this.seedIn(this.state.projected, team);
  }

  private seedIn(seeds: number[], team: number): number {
    const at = seeds.indexOf(team);
    const per = seeds.length / this.state.conferences;
    return at < 0 ? 0 : (at % per) + 1;
  }

  /** A team's conference (0 or 1; always 0 without conferences). */
  conferenceOf(team: number): number {
    return Math.floor((this.teams[team]?.division ?? 0) / (this.divisions / this.state.conferences));
  }

  /** "Division 2", or "Red Division 2" with conferences. */
  divisionName(d: number): string {
    const per = this.divisions / this.state.conferences;
    const name = `Division ${(d % per) + 1}`;
    return this.state.conferences > 1 ? `${CONFERENCES[Math.floor(d / per)]} ${name}` : name;
  }

  private get divisions(): number {
    return Math.max(...this.teams.map((t) => t.division)) + 1;
  }

  /** The colors home and away wear on the field. */
  colors(home: number, away: number): [string, string] {
    return matchColors(this.teams[home], this.teams[away]);
  }

  /** "J. Smith (WR, ALB)". */
  tag(id: number): string {
    const n = this.names[String(id)];
    if (!n) return `#${id}`;
    return `${n[0]} (${n[2]}, ${this.teams[n[3]]?.abbr ?? "?"})`;
  }

  /** Saves the run to its slot. */
  async save(): Promise<void> {
    const slot: RunSlot = {
      id: this.slot,
      seed: this.seed,
      team: this.human,
      teamName: this.team?.name ?? "Spectating",
      colors: this.team?.colors ?? SPECTATOR_COLORS,
      label: this.state.stage === "Done" ? FINISHED : this.state.stage === "Draft" ? "Draft" : this.state.label,
      record: this.team?.record ?? null,
      updated: Date.now(),
      teams: this.teams.length,
      data: this.league.save(),
    };
    await saveRun(slot);
  }
}

/** `rows` in playoff order: the seeds (as of today), then the rest as they were. */
export function bySeed(s: Session, rows: Standing[]): Standing[] {
  const rank = (r: Standing) => s.projectedSeed(r.team) || 99;
  return [...rows].sort((a, b) => rank(a) - rank(b));
}

/** Every team by record; level ones in seed order, so a division's leader is
 * never under a team it's ahead of. */
export function overall(s: Session, rows: Standing[]): Standing[] {
  const pct = (r: Standing) => (r.wins + r.ties / 2) / Math.max(1, r.wins + r.losses + r.ties);
  const rank = (r: Standing) => s.projectedSeed(r.team) || 99;
  return [...rows].sort((a, b) => pct(b) - pct(a) || rank(a) - rank(b));
}

/** Upcoming games for a team this week: its opponent and whether it's home. */
export function opponentOf(s: Session, team: number, pending?: PendingWeek): { opponent: number; home: boolean } | null {
  const games = pending?.games ?? upcoming(s);
  for (const [h, a] of games) {
    if (h === team) return { opponent: a, home: true };
    if (a === team) return { opponent: h, home: false };
  }
  return null;
}

/** This week's games (the playoff round's after the regular season). */
export function upcoming(s: Session): [number, number][] {
  return parse<[number, number][]>(s.league.upcoming());
}

export function record(r: [number, number, number] | null | undefined): string {
  if (!r) return "0-0";
  return r[2] ? `${r[0]}-${r[1]}-${r[2]}` : `${r[0]}-${r[1]}`;
}

/** 1 → "1st", 12 → "12th", 23 → "23rd". */
export function ordinal(n: number): string {
  const teen = n % 100 >= 11 && n % 100 <= 13;
  const suffix = teen ? "th" : (["th", "st", "nd", "rd"][n % 10] ?? "th");
  return `${n}${suffix}`;
}

export function heightLabel(inches: number): string {
  const i = Math.round(inches);
  return `${Math.floor(i / 12)}'${i % 12}"`;
}

/** A color's relative luminance (WCAG): 0 black, 1 white. */
function luminance(hex: string): number {
  const n = parseInt(hex.slice(1), 16);
  const [r, g, b] = [(n >> 16) & 255, (n >> 8) & 255, n & 255].map((c) => {
    const x = c / 255;
    return x <= 0.04045 ? x / 12.92 : ((x + 0.055) / 1.055) ** 2.4;
  });
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}

/** The text color that reads on `hex`: black or white, whichever contrasts more. */
export function ink(hex: string): string {
  const l = luminance(hex);
  // #111 is 0.0056.
  return (l + 0.05) / 0.0556 > 1.05 / (l + 0.05) ? "#111" : "#fff";
}

/** Whether a tag in `hex` would sink into the dark felt. */
export function isDark(hex: string): boolean {
  return luminance(hex) < 0.05;
}

const GRADE_ORDER = ["A+", "A", "A-", "B+", "B", "B-", "C+", "C", "C-", "D+", "D", "D-", "F"];

/** His best `n` ratings among the ones his position's OVR uses, by grade. */
export function topTraits(p: PlayerView, n = 3): Rating[] {
  const rank = (g: string) => GRADE_ORDER.indexOf(g);
  return p.ratings
    .filter((r) => p.key.includes(r.attr))
    .sort((a, b) => rank(a.grade) - rank(b.grade) || b.rating - a.rating)
    .slice(0, n);
}

/**
 * A rating's standing among every player at his position, for coloring it:
 * "elite" (top 10%), "good" (top 25%), "weak" (bottom 25%), "poor" (bottom
 * 10%), or "" in between.
 */
export function pctClass(pct: number | undefined): string {
  if (pct === undefined) return "";
  if (pct >= 90) return "elite";
  if (pct >= 75) return "good";
  if (pct <= 10) return "poor";
  if (pct <= 25) return "weak";
  return "";
}

/** Grade letter to a color, A green through F red. */
export function gradeColor(grade: string): string {
  const g = grade[0];
  return { A: "#2fbf71", B: "#8bc34a", C: "#e8c547", D: "#f08a3c", F: "#e04a3c" }[g] ?? "#9aa79d";
}

/** A grade letter's color as text on cream (each at least 4.5:1 there; `gradeColor` is for dark backgrounds and bars). */
export function gradeInk(grade: string): string {
  return { A: "#17703d", B: "#3f6f14", C: "#7d5f00", D: "#a34a0c", F: "#b3261e" }[grade[0]] ?? "#555";
}

/** The tier colors, best first, then the bottom quarter's. */
const TIER_COLORS = ["#ffcf3f", "#c79bff", "#72c8ff"];
const BOTTOM_COLOR = "#ef7b62";
/** The mid-pack badge (no tier). */
export const PLAIN_TIER = "#d9d2bd";

type TierInfo = { tiers: [string, number][]; bottom: [string, number] };
let tierCache: TierInfo | null = null;
function tierInfoCached(): TierInfo {
  tierCache ??= parse<TierInfo>(tierInfo());
  return tierCache;
}

/**
 * An OVR's tier color: OVR means the same rank at every position (the
 * league's `ratings::TIERS`), so a higher OVR never gets a lower tier. Gold
 * for the top 5%, purple the top 10%, blue the top 25%, red the bottom 25%,
 * none between.
 */
export function tierColor(ovr: number): string | null {
  const { tiers, bottom } = tierInfoCached();
  const k = tiers.findIndex(([, min]) => ovr >= min);
  if (k >= 0) return TIER_COLORS[k] ?? null;
  return ovr <= bottom[1] ? BOTTOM_COLOR : null;
}

/** The tiers for a legend: [label, color]. */
export function tierLegend(): [string, string][] {
  const { tiers, bottom } = tierInfoCached();
  return [
    ...tiers.map(([name, min], k): [string, string] => [`${name} (${min}+)`, TIER_COLORS[k]]),
    [`${bottom[0]} (${bottom[1]} or less)`, BOTTOM_COLOR],
  ];
}

/** What a stat line can be about. */
export type StatKind = "pass" | "rush" | "receive" | "block" | "defend" | "kick" | "punt";
/** What each position group is there to do, most telling first. */
export const ITS_STATS: Record<string, StatKind[]> = {
  QB: ["pass", "rush", "receive"],
  RB: ["rush", "receive", "pass"],
  WR: ["receive", "rush", "pass"],
  TE: ["receive", "rush", "pass", "block"],
  OL: ["block"],
  K: ["kick"],
  P: ["punt"],
};
const DEFENDERS: StatKind[] = ["defend"];
/** Passing, rushing or receiving worth less than this share of a player's best isn't in his line. */
const WORTH_SAYING = 0.15;

/**
 * A short stat line for a game or a season ("21/30, 254 yds · 2 TD"): what
 * matters at his position (as shown: "OG", "WR"), first things first. A
 * quarterback's or a receiver's few carries are left out. With `about`,
 * only that.
 */
export function statLine(l: PlayerLine, position: string, about?: StatKind): string {
  const v = (k: string) => l[k] ?? 0;
  const r = (x: number) => Math.round(x);
  const won = (k: string) => `${r((100 * (v(k) - v(`${k}_lost`))) / Math.max(1, v(k)))}%`;
  const some = (n: number, label: string) => (n ? [`${n} ${label}`] : []);
  /** Each kind's words, and its size (yards, with a touchdown worth 20) to tell a sideline from the point. */
  const kinds: Record<StatKind, () => [string[], number]> = {
    pass: () =>
      v("pass_attempts")
        ? [[`${v("completions")}/${v("pass_attempts")}, ${r(v("pass_yards"))} yds`, ...some(v("pass_tds"), "TD"), ...some(v("interceptions_thrown"), "INT")], v("pass_yards") + 20 * v("pass_tds")]
        : [[], 0],
    rush: () => (v("rushes") ? [[`${v("rushes")} car, ${r(v("rush_yards"))} yds`, ...some(v("rush_tds"), "rush TD")], v("rush_yards") + 20 * v("rush_tds")] : [[], 0]),
    receive: () => (v("receptions") ? [[`${v("receptions")} rec, ${r(v("receiving_yards"))} yds`, ...some(v("receiving_tds"), "rec TD")], v("receiving_yards") + 20 * v("receiving_tds")] : [[], 0]),
    block: () => [v("pass_blocks") + v("run_blocks") ? [`${won("pass_blocks")} pass win, ${won("run_blocks")} run win, ${v("sacks_allowed")} sk allowed`] : [], 0],
    defend: () => {
      const d = [...some(v("tackles"), "tkl"), ...some(v("sacks"), "sk"), ...some(v("interceptions"), "INT"), ...some(v("forced_fumbles"), "FF"), ...some(v("passes_defended"), "PD")];
      const his: string[] = d.length ? [d.join(", ")] : [];
      // What a defensive back gave up: a game's throws, a season's rating.
      if (v("cover_targets") && ["CB", "S"].includes(groupOf(position))) {
        his.push(l.games > 1 ? `${ratingAgainst(l).toFixed(1)} rating against` : `${v("cover_catches")}/${v("cover_targets")}, ${r(v("cover_yards"))} yds allowed`);
      }
      return [his, 0];
    },
    kick: () => [v("fg_attempts") ? [`FG ${v("fg_made")}/${v("fg_attempts")}`] : [], 0],
    punt: () => [v("punts") ? [`${v("punts")} punts, ${(v("punt_yards") / v("punts")).toFixed(1)} avg`] : [], 0],
  };
  const his = (about ? [about] : (ITS_STATS[groupOf(position)] ?? DEFENDERS)).map((k) => kinds[k]()).filter(([words]) => words.length);
  const most = Math.max(...his.map(([, size]) => size));
  const said = his.filter(([, size]) => size === most || size >= WORTH_SAYING * most);
  // Blocking is a tight end's line only when he has no other.
  return (said.length > 1 ? said.filter(([, size]) => size > 0) : said).flatMap(([words]) => words).join(" · ");
}

/** Colors for two teams that differ enough on the field. */
export function matchColors(home: Team, away: Team): [string, string] {
  const dist = (a: string, b: string) => {
    const x = parseInt(a.slice(1), 16);
    const y = parseInt(b.slice(1), 16);
    return Math.hypot(((x >> 16) & 255) - ((y >> 16) & 255), ((x >> 8) & 255) - ((y >> 8) & 255), (x & 255) - (y & 255));
  };
  const h = home.colors[0];
  // His own colors if either stands out, or plain road white or black.
  const choices = [...away.colors, "#f4f4f4", "#1c1c1f"];
  return [h, choices.find((c) => dist(h, c) > 110) ?? "#f4f4f4"];
}

/** What home and away wear on the field: `matchColors`, each trimmed in its team's other color. */
export function matchKits(home: Team, away: Team): [Kit, Kit] {
  const [h, a] = matchColors(home, away);
  const kit = (t: Team, color: string): Kit => ({
    color,
    trim: color === t.colors[0] ? t.colors[1] : t.colors[0],
    pattern: t.pattern,
  });
  return [kit(home, h), kit(away, a)];
}

/** The position group of a shown position ("OG" → "OL", "DE" → "DL"). */
export function groupOf(label: string): string {
  return ({ OT: "OL", OG: "OL", C: "OL", DE: "DL", DT: "DL" } as Record<string, string>)[label] ?? label;
}

/** NFL passer rating, from attempts, completions, yards, touchdowns and interceptions (NaN without an attempt). */
export function passerRating(att: number, cmp: number, yards: number, tds: number, ints: number): number {
  if (!att) return NaN;
  const c = (x: number) => Math.max(0, Math.min(2.375, x));
  return ((c((cmp / att - 0.3) * 5) + c((yards / att - 3) * 0.25) + c((tds / att) * 20) + c(2.375 - (ints / att) * 25)) / 6) * 100;
}
/** What passers rated throwing at the man he covered. */
export const ratingAgainst = (l: PlayerLine): number =>
  passerRating(l.cover_targets ?? 0, l.cover_catches ?? 0, l.cover_yards ?? 0, l.cover_tds ?? 0, l.cover_interceptions ?? 0);

type PointsInfo = { offense: [string, number][]; defense: [string, number][]; kicker: [string, number][]; blocking: [string, number][] };
let pointsCache: PointsInfo | null = null;

/**
 * Fantasy-style points for a line (the league's own tables,
 * `league::stats`): offense for offensive players, blocking for linemen, defense for
 * defenders, kicks for kickers; punters none. In a stats table, `categoryPoints`.
 */
export function points(l: PlayerLine, position: string): number {
  pointsCache ??= parse<PointsInfo>(pointsInfo());
  const g = groupOf(position);
  const table =
    g === "OL"
      ? pointsCache.blocking
      : ["QB", "RB", "WR", "TE"].includes(g)
        ? pointsCache.offense
        : ["DL", "LB", "CB", "S"].includes(g)
          ? pointsCache.defense
          : g === "K"
            ? pointsCache.kicker
            : [];
  return table.reduce((sum, [k, w]) => sum + w * (l[k] ?? 0), 0);
}

/** The offense's points that belong to each stats category (`statcols`). */
const CATEGORY_STATS: Record<string, string[]> = {
  passing: ["pass_yards", "pass_tds", "interceptions_thrown"],
  rushing: ["rush_yards", "rush_tds"],
  receiving: ["receptions", "receiving_yards", "receiving_tds"],
};
/** And the defense's that belong to coverage. */
const COVERAGE_STATS = ["interceptions", "passes_defended", "cover_saved", "cover_tds"];
/** Returns score like rushing: a tenth a yard, 6 a touchdown. */
const RETURN_POINTS: [string, number][] = [
  ["kick_return_yards", 0.1],
  ["punt_return_yards", 0.1],
  ["return_tds", 6],
];

/**
 * Points from one stats category alone (a quarterback's rushing, not his
 * passing), for sorting and comparing players in its table. The weights are
 * `points`' own; lost fumbles count only in the total, since the line
 * doesn't say how he lost them.
 */
export function categoryPoints(l: PlayerLine, category: string): number {
  pointsCache ??= parse<PointsInfo>(pointsInfo());
  const table =
    category === "defense"
      ? pointsCache.defense
      : category === "coverage"
        ? pointsCache.defense.filter(([k]) => COVERAGE_STATS.includes(k))
      : category === "special"
        ? [...pointsCache.kicker, ...RETURN_POINTS]
        : category === "blocking"
          ? pointsCache.blocking
          : pointsCache.offense.filter(([k]) => CATEGORY_STATS[category]?.includes(k));
  return table.reduce((sum, [k, w]) => sum + w * (l[k] ?? 0), 0);
}

/** Every team's starters right now (the top of each depth order). */
export function starters(s: Session): Set<number> {
  const out = new Set<number>();
  for (const t of s.teams) {
    const d = parse<DepthView>(s.league.depthChart(t.id));
    for (const [pos, ids] of Object.entries(d.order)) for (const id of ids.slice(0, d.starters[pos] ?? 1)) out.add(id);
  }
  return out;
}

/** A playoff round for a narrow week column: "Wild Card Round" → "WC", "Round 1" → "R1" (the names: `LeagueConfig::round_label`). */
export function shortRound(label: string): string {
  const known: Record<string, string> = { "Wild Card Round": "WC", "Divisional Round": "DIV", "Conference Championships": "CONF", Quarterfinals: "QF", Semifinals: "SF", Final: "Final" };
  return known[label] ?? label.replace(/^Round /, "R");
}

/** "Jalen Hayes" → "J. Hayes". */
export function shortName(full: string): string {
  const parts = full.split(" ");
  return parts.length > 1 ? `${parts[0][0]}. ${parts.slice(1).join(" ")}` : full;
}

/**
 * What happened on a play with the players' names: `text` has each one's id
 * in braces. `summary` (by role) stands in where there's none, from an older
 * save. `display` shapes each name (the initial and last name by default).
 */
export function named(s: Session, play: { summary: string | null; text?: string }, display: (full: string) => string = shortName): string {
  if (!play.text) return play.summary ?? "";
  return play.text.replace(/\{(\d+)\}/g, (_, id: string) => display(s.names[id]?.[0] ?? "a player"));
}
