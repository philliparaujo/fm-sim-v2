// The league run as the screens use it: types for the JSON the WASM
// `League` hands out, and a `Session` that owns the run, caches the views
// that only change between weeks, and saves after every change.

import { Broadcast, League, installInfo, ratingInfo } from "../wasm/fm_sim";
import { saveRun, type RunSlot } from "./store";

export { Broadcast, League };

export type Stage = "Draft" | "Regular" | "Playoffs" | "Done";

export type State = {
  stage: Stage;
  week: number;
  weeks: number;
  label: string;
  human: number | null;
  injuries: boolean;
  onClock: number | null;
  round: number;
  pick: number;
  champion: number | null;
  seeds: number[];
  news: string[];
};

export type Tendencies = {
  pass: number;
  deep: number;
  outside: number;
  heavy: number;
  blitz: number;
  man: number;
  two_high: number;
};

export type Team = {
  id: number;
  name: string;
  abbr: string;
  colors: [string, string];
  division: number;
  strategy: string;
  tendencies: Tendencies;
  strength: number;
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
  team: number | null;
  rookie: boolean;
  drafted: { round: number; pick: number; team: number } | null;
  out: number;
  moves: string[];
  /** The ratings that matter most at his position. */
  key: string[];
  ratings: Rating[];
  percentiles?: { ovr: number; ratings: { attr: string; pct: number }[] };
  season?: PlayerLine | null;
  postseason?: PlayerLine | null;
};

export type Pick = { round: number; overall: number; team: number; player: number };

export type DraftView = { pool: PlayerView[]; picks: Pick[]; order: number[]; suggestion: number | null };

export type DepthView = {
  order: Record<string, number[]>;
  /** Starters at each position (the top of its order). */
  starters: Record<string, number>;
  manual: string[];
  fullback: number | null;
  /** Who returns kicks: the named returner, or the automatic pick. */
  returner: number | null;
  namedReturner: number | null;
};

export type Install = "RunOffense" | "PassOffense" | "RunDefense" | "PassDefense" | "PassRush";
export type Intensity = "Light" | "Normal" | "Hard";
export type Focus = { position: string; attr: string };
export type TrainingPlan = { focus: Focus[]; intensity: Intensity; install: Install | null };
export type Scouting = {
  team: number;
  tendencies: Tendencies;
  installs: [Install, number][];
  threats: [number, number][];
};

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

export type Schedule = { divisions: number[][]; games: { week: number; home: number; away: number }[] };

export type Awards = {
  mvp: number | null;
  offensive_player: number | null;
  defensive_player: number | null;
  offensive_rookie: number | null;
  defensive_rookie: number | null;
  all_league: [string, number][];
};

export type PendingWeek = { games: [number, number][]; round: number | null; label: string } | null;

/** One line of the play-by-play (`sim::game::PlayRecord`). */
export type PlayRecord = {
  index: number;
  period: number;
  clock: string;
  team: number;
  situation: string;
  play: string;
  summary: string;
  score: [number, number];
  before: [number, number];
  kind: string;
  outcome: string;
  yards: number;
  turnover: boolean;
};

export type RatingInfo = { attr: string; abbr: string; name: string; group: string; style: boolean; about: string };
export type InstallInfo = { install: Install; label: string; attrs: string[] };

/** [name, number, position, team] by player id. */
export type Names = Record<string, [string, number, string, number]>;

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

let installCache: InstallInfo[] | null = null;
export function installs(): InstallInfo[] {
  installCache ??= parse<InstallInfo[]>(installInfo());
  return installCache;
}

/**
 * A run in progress: the WASM league, its save slot, and the views that
 * change only when the run does (`refresh` after each change).
 */
export class Session {
  state: State;
  teams: Team[];
  names: Names;

  constructor(
    readonly league: League,
    readonly slot: number,
    readonly seed: number,
  ) {
    this.state = parse<State>(league.state());
    this.teams = parse<Team[]>(league.teams());
    this.names = parse<Names>(league.names());
  }

  get human(): number {
    return this.state.human ?? 0;
  }

  get team(): Team {
    return this.teams[this.human];
  }

  refresh() {
    this.state = parse<State>(this.league.state());
    this.teams = parse<Team[]>(this.league.teams());
    this.names = parse<Names>(this.league.names());
  }

  name(id: number): string {
    return this.names[String(id)]?.[0] ?? `#${id}`;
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
      teamName: this.team.name,
      colors: this.team.colors,
      label: this.state.stage === "Done" ? "Season over" : this.state.stage === "Draft" ? "Draft" : this.state.label,
      record: this.team.record,
      updated: Date.now(),
      data: this.league.save(),
    };
    await saveRun(slot);
  }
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

export function heightLabel(inches: number): string {
  const i = Math.round(inches);
  return `${Math.floor(i / 12)}'${i % 12}"`;
}

/** The text color that reads on `hex`. */
export function ink(hex: string): string {
  const n = parseInt(hex.slice(1), 16);
  const [r, g, b] = [(n >> 16) & 255, (n >> 8) & 255, n & 255];
  return 0.299 * r + 0.587 * g + 0.114 * b > 150 ? "#111" : "#fff";
}

/** Grade letter to a color, A green through F red. */
export function gradeColor(grade: string): string {
  const g = grade[0];
  return { A: "#2fbf71", B: "#8bc34a", C: "#e8c547", D: "#f08a3c", F: "#e04a3c" }[g] ?? "#9aa79d";
}

/** Colors for two teams that differ enough on the field. */
export function matchColors(home: Team, away: Team): [string, string] {
  const dist = (a: string, b: string) => {
    const x = parseInt(a.slice(1), 16);
    const y = parseInt(b.slice(1), 16);
    return Math.hypot(((x >> 16) & 255) - ((y >> 16) & 255), ((x >> 8) & 255) - ((y >> 8) & 255), (x & 255) - (y & 255));
  };
  const h = home.colors[0];
  const a = dist(h, away.colors[0]) > 110 ? away.colors[0] : away.colors[1];
  return [h, a];
}
