// What teams do in a whole game, from their regular season's totals
// (`League.teamTotals`): points, yards, first downs and the rest, for the
// teams table and the analytics page, a team's own or what it allowed, and
// the league's average.
import type { TeamStats } from "./league";

/** A season's sums: the team's own, and its opponents'. */
export type Totals = { games: number; for: Partial<TeamStats>; against: Partial<TeamStats> };
export type Side = "for" | "against";

export type GameStat = {
  key: string;
  label: string;
  title: string;
  get: (t: Totals) => number;
  digits?: number;
  pct?: boolean;
  /** Less is better. */
  low: boolean;
  show?: (x: number) => string;
};

/** Every team's sums as one team's: an average team's games and a whole league's rates. */
export function leagueTotals(all: Totals[]): Totals {
  const out: Totals = { games: 0, for: {}, against: {} };
  for (const t of all) {
    out.games += t.games;
    for (const side of ["for", "against"] as const) {
      for (const [k, x] of Object.entries(t[side])) if (typeof x === "number") out[side][k] = (out[side][k] ?? 0) + x;
    }
  }
  return out;
}

export const total = (t: Totals, side: Side, k: string): number => (t[side][k] as number | undefined) ?? 0;
export const netPassing = (t: Totals, side: Side) => total(t, side, "pass_yards") - total(t, side, "sack_yards");
export const turnovers = (t: Totals, side: Side) => total(t, side, "interceptions") + total(t, side, "fumbles_lost");

const clock = (s: number) => `${Math.floor(s / 60)}:${String(Math.floor(s % 60)).padStart(2, "0")}`;

/** What a team does in a game on `side`: its own, or what it allowed. */
export function perGame(side: Side): GameStat[] {
  const low = side === "against";
  const what = low ? "allowed " : "";
  const a = (key: string, label: string, title: string, sum: (t: Totals) => number, worse = low): GameStat => ({
    key,
    label,
    title: `${title} ${what}a game`,
    get: (t) => sum(t) / (t.games || NaN),
    low: worse,
  });
  return [
    a("ppg", "Points", "Points", (t) => total(t, side, "points")),
    a("ypg", "Yards", "Yards, net of sacks,", (t) => netPassing(t, side) + total(t, side, "rush_yards")),
    a("fdg", "First downs", "First downs", (t) => total(t, side, "first_downs")),
    a("pypg", "Passing yards", "Passing yards, net of sacks,", (t) => netPassing(t, side)),
    a("rypg", "Rushing yards", "Rushing yards", (t) => total(t, side, "rush_yards")),
    a("plays", "Plays", "Plays from scrimmage", (t) => total(t, side, "plays")),
    {
      key: "ypp",
      label: "Yards a play",
      title: `Yards ${what}a play, sacks counted`,
      get: (t) => (netPassing(t, side) + total(t, side, "rush_yards")) / (total(t, side, "plays") || NaN),
      digits: 2,
      low,
    },
    {
      key: "third",
      label: "3rd down %",
      title: `3rd downs converted ${what}`.trim(),
      get: (t) => (100 * total(t, side, "third_conversions")) / (total(t, side, "third_downs") || NaN),
      pct: true,
      low,
    },
    { ...a("tog", low ? "Takeaways" : "Giveaways", "", (t) => turnovers(t, side), !low), title: low ? "Interceptions and fumbles taken a game" : "Interceptions thrown and fumbles lost a game" },
    { ...a("top", "Possession", "Time with the ball", (t) => total(t, side, "possession")), show: clock },
  ];
}
