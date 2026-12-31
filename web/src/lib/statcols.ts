// The stat columns every table uses, the season's and a game's box score
// alike: each category (passing, rushing, receiving, blocking, defense,
// special teams) with who has a line in it, its default sort (a column,
// or "pts": the category's points), and its columns.
// A column marked `season` (per game) only makes sense over a season.

import type { PlayerLine } from "./league";

export type Col = { key: string; label: string; get: (l: PlayerLine) => number; digits?: number; title?: string; season?: boolean };
export type Cat = { key: string; label: string; has: (l: PlayerLine) => boolean; sort: string; cols: Col[] };
export const v = (l: PlayerLine, k: string) => l[k] ?? 0;
/** `a` a `b`; NaN (shown blank) with nothing to divide by. */
export const per = (a: number, b: number) => (b ? a / b : NaN);
/** NFL passer rating. */
export function rating(l: PlayerLine): number {
  const att = v(l, "pass_attempts");
  if (!att) return NaN;
  const c = (x: number) => Math.max(0, Math.min(2.375, x));
  const a = c((v(l, "completions") / att - 0.3) * 5);
  const b = c((v(l, "pass_yards") / att - 3) * 0.25);
  const t = c((v(l, "pass_tds") / att) * 20);
  const i = c(2.375 - (v(l, "interceptions_thrown") / att) * 25);
  return ((a + b + t + i) / 6) * 100;
}
const col = (key: string, label: string, digits = 0, title?: string): Col => ({ key, label, get: (l) => v(l, key), digits, title });

export const STAT_CATS: Cat[] = [
  {
    key: "passing",
    label: "Passing",
    has: (l) => v(l, "pass_attempts") > 0,
    sort: "pass_yards",
    cols: [
      col("completions", "Cmp"),
      col("pass_attempts", "Att"),
      { key: "pct", label: "Pct", get: (l) => 100 * per(v(l, "completions"), v(l, "pass_attempts")), digits: 1 },
      col("pass_yards", "Yds"),
      { key: "ypa", label: "Y/A", get: (l) => per(v(l, "pass_yards"), v(l, "pass_attempts")), digits: 1 },
      col("pass_tds", "TD"),
      col("interceptions_thrown", "INT"),
      col("sacked", "Sk", 0, "Times sacked"),
      { key: "rate", label: "Rate", get: rating, digits: 1, title: "Passer rating" },
      { key: "ypg", label: "Yds/G", get: (l) => per(v(l, "pass_yards"), l.games), digits: 1, season: true },
    ],
  },
  {
    key: "rushing",
    label: "Rushing",
    has: (l) => v(l, "rushes") > 0,
    sort: "rush_yards",
    cols: [
      col("rushes", "Att"),
      col("rush_yards", "Yds"),
      { key: "ypc", label: "Avg", get: (l) => per(v(l, "rush_yards"), v(l, "rushes")), digits: 1 },
      col("rush_tds", "TD"),
      col("rush_long", "Long"),
      { key: "ybc", label: "YBC", get: (l) => per(v(l, "rush_before"), v(l, "rushes")), digits: 1, title: "Yards before contact, a carry" },
      { key: "yaco", label: "YACO", get: (l) => per(v(l, "rush_yards") - v(l, "rush_before"), v(l, "rushes")), digits: 1, title: "Yards after contact, a carry" },
      col("scrambles", "Scr", 0, "Scrambles: dropbacks he ran with, counted in his carries"),
      col("scramble_yards", "Scr yds", 0, "Yards on scrambles, counted in his rushing"),
      col("fumbles", "Fum"),
      { key: "cpg", label: "Att/G", get: (l) => per(v(l, "rushes"), l.games), digits: 1, season: true, title: "Carries a game" },
      { key: "ypg", label: "Yds/G", get: (l) => per(v(l, "rush_yards"), l.games), digits: 1, season: true },
    ],
  },
  {
    key: "receiving",
    label: "Receiving",
    has: (l) => v(l, "targets") > 0,
    sort: "receiving_yards",
    cols: [
      col("targets", "Tgt"),
      col("receptions", "Rec"),
      col("receiving_yards", "Yds"),
      { key: "ypr", label: "Avg", get: (l) => per(v(l, "receiving_yards"), v(l, "receptions")), digits: 1 },
      col("receiving_tds", "TD"),
      col("receiving_long", "Long"),
      col("yards_after_catch", "YAC"),
      col("drops", "Drops"),
      { key: "ypg", label: "Yds/G", get: (l) => per(v(l, "receiving_yards"), l.games), digits: 1, season: true },
    ],
  },
  {
    key: "blocking",
    label: "Blocking",
    has: (l) => v(l, "pass_blocks") + v(l, "run_blocks") > 0,
    sort: "pts",
    cols: [
      col("pass_blocks", "Pass blk", 0, "Pass-blocking snaps"),
      { key: "pbw", label: "Pass win%", get: (l) => 100 * per(v(l, "pass_blocks") - v(l, "pass_blocks_lost"), v(l, "pass_blocks")), digits: 1, title: "Pass blocks he wasn't beaten on within 2.5 seconds" },
      col("run_blocks", "Run blk", 0, "Run-blocking snaps"),
      { key: "rbw", label: "Run win%", get: (l) => 100 * per(v(l, "run_blocks") - v(l, "run_blocks_lost"), v(l, "run_blocks")), digits: 1, title: "Run blocks his man didn't shed within 2.5 seconds" },
      col("pressures_allowed", "Pres", 0, "Pressures allowed"),
      col("sacks_allowed", "Sk", 0, "Sacks allowed"),
    ],
  },
  {
    key: "defense",
    label: "Defense",
    has: (l) => v(l, "tackles") + v(l, "sacks") + v(l, "interceptions") + v(l, "passes_defended") > 0,
    sort: "tackles",
    cols: [
      col("tackles", "Tkl"),
      col("tackles_for_loss", "TFL"),
      col("sacks", "Sk"),
      col("pressures", "Pres", 0, "Pressures"),
      col("pass_rushes", "Rush", 0, "Snaps he rushed the passer"),
      { key: "rwin", label: "Rush win%", get: (l) => 100 * per(v(l, "rush_wins"), v(l, "pass_rushes")), digits: 1, title: "Pass rushes he beat his block on within 2.5 seconds" },
      { key: "dbl", label: "Dbl%", get: (l) => 100 * per(v(l, "doubled"), v(l, "pass_rushes")), digits: 1, title: "Pass rushes he was double-teamed on" },
      col("interceptions", "INT"),
      col("passes_defended", "PD", 0, "Passes defended"),
      col("forced_fumbles", "FF"),
      col("fumble_recoveries", "FR"),
      col("defensive_tds", "TD"),
    ],
  },
  {
    key: "special",
    label: "Special teams",
    has: (l) => v(l, "fg_attempts") + v(l, "xp_attempts") + v(l, "punts") + v(l, "kick_returns") + v(l, "punt_returns") > 0,
    sort: "pts",
    cols: [
      col("fg_made", "FGM"),
      col("fg_attempts", "FGA"),
      { key: "fgpct", label: "FG%", get: (l) => 100 * per(v(l, "fg_made"), v(l, "fg_attempts")), digits: 1 },
      col("fg_long", "Long"),
      col("xp_made", "XPM"),
      col("xp_attempts", "XPA"),
      col("punts", "Punts"),
      { key: "pavg", label: "P Avg", get: (l) => per(v(l, "punt_yards"), v(l, "punts")), digits: 1 },
      col("kick_returns", "KR", 0, "Kickoff returns"),
      col("kick_return_yards", "KR Yds"),
      { key: "kravg", label: "KR Avg", get: (l) => per(v(l, "kick_return_yards"), v(l, "kick_returns")), digits: 1 },
      col("punt_returns", "PR", 0, "Punt returns"),
      col("punt_return_yards", "PR Yds"),
      { key: "pravg", label: "PR Avg", get: (l) => per(v(l, "punt_return_yards"), v(l, "punt_returns")), digits: 1 },
      col("return_tds", "TD", 0, "Return touchdowns"),
    ],
  },
];

/** A player card's game log: the categories for each position group (else defense), and the columns of each that fit. */
const LOG_CATS: Record<string, string[]> = {
  QB: ["passing", "rushing"],
  RB: ["rushing", "receiving"],
  WR: ["receiving"],
  TE: ["receiving", "blocking"],
  OL: ["blocking"],
  K: ["kicking"],
  P: ["punting"],
};
const LOG_COLS: Record<string, string[]> = {
  passing: ["completions", "pass_attempts", "pass_yards", "pass_tds", "interceptions_thrown", "sacked", "rate"],
  rushing: ["rushes", "rush_yards", "ypc", "rush_tds", "fumbles"],
  receiving: ["targets", "receptions", "receiving_yards", "receiving_tds", "receiving_long"],
  blocking: ["pass_blocks", "pbw", "run_blocks", "rbw", "pressures_allowed", "sacks_allowed"],
  defense: ["tackles", "tackles_for_loss", "sacks", "pressures", "interceptions", "passes_defended", "forced_fumbles", "fumble_recoveries", "defensive_tds"],
};
/** Special teams by job, which the season tables keep together. */
const SPECIAL: Record<string, [string, string[]]> = {
  kicking: ["Kicking", ["fg_made", "fg_attempts", "fg_long", "xp_made", "xp_attempts"]],
  punting: ["Punting", ["punts", "pavg"]],
  returns: ["Returns", ["kick_returns", "kick_return_yards", "punt_returns", "punt_return_yards", "return_tds"]],
};
/** The game log's columns for a player: his position's, then rushing, receiving and returns if he has any in `lines`. */
export function logCats(group: string, lines: PlayerLine[]): { key: string; label: string; cols: Col[] }[] {
  const his = LOG_CATS[group] ?? ["defense"];
  const did = (keys: string[]) => lines.some((l) => keys.some((k) => v(l, k) > 0));
  const also = [
    ...(did(["rushes"]) ? ["rushing"] : []),
    ...(did(["targets"]) ? ["receiving"] : []),
    ...(did(["kick_returns", "punt_returns"]) ? ["returns"] : []),
  ].filter((k) => !his.includes(k));
  return [...his, ...also].map((key) => {
    const cat = STAT_CATS.find((c) => c.key === (key in SPECIAL ? "special" : key)) as Cat;
    const [label, keys] = SPECIAL[key] ?? [cat.label, LOG_COLS[key]];
    return { key, label, cols: keys.map((k) => cat.cols.find((c) => c.key === k)).filter((c): c is Col => c !== undefined) };
  });
}

/** A column's value as shown. */
export const fmt = (x: number, digits = 0) => (Number.isNaN(x) ? "" : digits ? x.toFixed(digits) : String(Math.round(x)));
