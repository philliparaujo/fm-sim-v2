// The booth's research desk: everything the commentators know before the
// kickoff. Records and streaks, each unit's rank, every player's season and
// where it ranks, who's hurt, when these two last met, what's at stake.
// Read once per game from the league's own views, so nothing they say is
// made up. No Svelte and no DOM here: `scripts/booth.mjs` runs it in Node.

import type { DepthView, DraftView, GameResult, League, LoggedGame, Names, PlayerLine, PlayerView, Score, Standing, State, Team, Tendencies, WeekHonors } from "../league";
import { markOf } from "./names.ts";
import { oddsOf, type Odds } from "./odds.ts";

export type Man = {
  id: number;
  name: string;
  /** A mark that stands for him in a line: his last name, or more of it when he's new to the listener (`names`). */
  last: string;
  /** His last name itself. */
  surname: string;
  /** As shown ("DE") and its group ("DL"). */
  position: string;
  group: string;
  team: number;
  ovr: number;
  pct: number;
  rookie: boolean;
  drafted: { round: number; pick: number; team: number } | null;
  /** Weeks he's out. */
  out: number;
  /** His best ratings at what his position does: [name, 0–100]. */
  traits: [string, number][];
  season: PlayerLine | null;
};

export type Result = { week: number; round: number | null; opponent: number; home: boolean; us: number; them: number };
export type UnitName = "Overall" | "Offense" | "Defense" | "PassOffense" | "RushOffense" | "PassDefense" | "RushDefense" | "SpecialTeams";

export type Side = {
  id: number;
  city: string;
  nick: string;
  name: string;
  ovr: number;
  ovrRank: number;
  offenseRank: number;
  defenseRank: number;
  offense: number;
  defense: number;
  tendencies: Tendencies;
  aggression: number;
  wins: number;
  losses: number;
  ties: number;
  /** "3 and 1". */
  record: string;
  /** Wins in a row, or losses as a negative. */
  streak: number;
  results: Result[];
  /** Unit ranks from games played. */
  units: Partial<Record<UnitName, number>>;
  /** What its season comes to, play by play (none before it has played three). */
  facts: Partial<Record<FactName, Fact>>;
  pointsFor: number;
  pointsAgainst: number;
  /** In the playoffs, or if the season ended today; 0 when out of them. */
  seed: number;
  depth: DepthView;
  starters: Set<number>;
  /** Starters who aren't playing, best first. */
  missing: Man[];
  /** The healthy starters, best first. */
  stars: Man[];
};

export type Desk = {
  /** [home, away]. */
  sides: [Side, Side];
  men: Map<number, Man>;
  teams: { id: number; city: string; nick: string; division: number; wins: number; losses: number; ties: number; streak: number; pointsFor: number; pointsAgainst: number }[];
  week: number;
  weeks: number;
  playoffs: boolean;
  /** "Semifinals" in the playoffs. */
  round: string;
  /** The championship, on a neutral field. */
  title: boolean;
  divisional: boolean;
  /** When they've met already this season, latest last (from the home side's view). */
  met: Result[];
  /** Games have been played this season. */
  underway: boolean;
  /** His rank in the league in a stat (1 the leader; 0 unranked), with `more` added to it today. */
  rank: (id: number, stat: string, more?: number) => number;
  /** His last game, if he played in one. */
  lastGame: (id: number) => PlayerLine | null;
  /** How he does at something that takes more than counting, and his place among those who do it (none if he hasn't done it enough). */
  rate: (id: number, what: RateName) => Fact | null;
  odds: Odds;
  /** He missed this many games with an injury, and plays tonight (0 if he didn't). */
  back: (id: number) => number;
  /** Every game he has played, the latest last. */
  games: (id: number) => PlayerLine[];
  /** Last week's games, the whole league's: [home, away, score]. */
  lately: [number, number, [number, number]][];
  draft: DraftBook;
  /** Last week's players of the week. */
  honored: Map<number, "Offense" | "Defense">;
};

type Source = Pick<League, "state" | "teams" | "names" | "roster" | "depthChart" | "standings" | "scores" | "seasonLines" | "unitScores" | "teamTotals" | "gameLog" | "playersOfWeek" | "draft">;

const parse = <T>(json: string): T => JSON.parse(json) as T;
const GROUPS: Record<string, string> = { OT: "OL", OG: "OL", C: "OL", DE: "DL", DT: "DL" };
export const groupOf = (position: string): string => GROUPS[position] ?? position;
/** Positions a broadcast introduces, in the depth chart's groups. */
const FEATURED = ["QB", "RB", "WR", "TE", "OL", "DL", "LB", "CB", "S"];
const WORTH_A_MENTION = 78;

export function readDesk(league: Source, home: number, away: number): Desk {
  const state = parse<State>(league.state());
  const teams = parse<Team[]>(league.teams());
  const names = parse<Names>(league.names());
  const standings = parse<Standing[]>(league.standings());
  const scores = parse<Score[]>(league.scores());
  const units = parse<{ unit: UnitName; ranks: number[] }[]>(league.unitScores());
  const lines = new Map(parse<PlayerLine[]>(league.seasonLines(false)).map((l) => [l.id, l]));
  const honors = parse<WeekHonors | null>(league.playersOfWeek());
  const split = (name: string): [string, string] => {
    const at = name.lastIndexOf(" ");
    return at < 0 ? [name, name] : [name.slice(0, at), name.slice(at + 1)];
  };

  const men = new Map<number, Man>();
  const results = (id: number): Result[] =>
    scores
      .filter((g) => g[2] === id || g[3] === id)
      .map(([week, round, h, a, s]) => {
        const at = h === id ? 0 : 1;
        return { week, round, opponent: at === 0 ? a : h, home: at === 0, us: s[at], them: s[1 - at] };
      });
  const rankOf = (id: number, get: (t: Team) => number) => teams.filter((t) => get(t) > get(teams[id])).length + 1;
  const playoffs = state.stage === "Playoffs";
  const facts = readFacts(parse<Totals[]>(league.teamTotals()));

  const side = (id: number): Side => {
    const t = teams[id];
    const [city, nick] = split(t.name);
    const depth = parse<DepthView>(league.depthChart(id));
    const starters = new Set(Object.entries(depth.order).flatMap(([pos, ids]) => ids.slice(0, depth.starters[pos] ?? 1)));
    for (const p of parse<PlayerView[]>(league.roster(id))) {
      const [, last] = split(p.name);
      men.set(p.id, {
        id: p.id,
        name: p.name,
        last: markOf(p.id),
        surname: last,
        position: p.position,
        group: p.group,
        team: id,
        ovr: p.ovr,
        pct: p.pct,
        rookie: p.rookie,
        drafted: p.drafted,
        out: p.out,
        traits: p.ratings
          .filter((r) => p.key.includes(r.attr) && r.rating >= WORTH_A_MENTION)
          .sort((a, z) => z.rating - a.rating)
          .map((r) => [r.name.toLowerCase(), r.rating]),
        season: lines.get(p.id) ?? null,
      });
    }
    const line = standings.find((s) => s.team === id);
    const his = [...starters].map((k) => men.get(k)).filter((p): p is Man => !!p && FEATURED.includes(p.group));
    const best = (a: Man, z: Man) => z.ovr - a.ovr;
    const run = /^([WL])(\d+)$/.exec(line?.streak ?? "");
    const seeds = state.projected;
    const at = seeds.indexOf(id);
    const [wins, losses, ties] = [line?.wins ?? 0, line?.losses ?? 0, line?.ties ?? 0];
    return {
      id,
      city,
      nick,
      name: t.name,
      ovr: Math.round(t.ovr.overall),
      ovrRank: rankOf(id, (x) => x.ovr.overall),
      offenseRank: rankOf(id, (x) => x.ovr.offense),
      defenseRank: rankOf(id, (x) => x.ovr.defense),
      offense: t.ovr.offense,
      defense: t.ovr.defense,
      tendencies: t.tendencies,
      aggression: t.aggression,
      wins,
      losses,
      ties,
      record: `${wins} and ${losses}${ties ? ` and ${ties}` : ""}`,
      streak: run ? (run[1] === "W" ? 1 : -1) * Number(run[2]) : 0,
      results: results(id),
      units: Object.fromEntries(units.map((u) => [u.unit, u.ranks[id]])),
      facts: facts(id),
      pointsFor: line?.points_for ?? 0,
      pointsAgainst: line?.points_against ?? 0,
      seed: at < 0 || !scores.length ? 0 : (at % (seeds.length / state.conferences)) + 1,
      depth,
      starters,
      missing: [...men.values()].filter((p) => p.team === id && p.out > 0 && FEATURED.includes(p.group) && starterBefore(p, depth, men)).sort(best),
      stars: his.filter((p) => p.out === 0).sort(best),
    };
  };
  const sides: [Side, Side] = [side(home), side(away)];

  // Every stat's leaders are sorted once, when first asked for.
  const sorted = new Map<string, number[]>();
  const rank = (id: number, stat: string, more = 0): number => {
    let all = sorted.get(stat);
    if (!all) {
      all = [...lines.values()].map((l) => l[stat] ?? 0).filter((v) => v > 0).sort((a, z) => z - a);
      sorted.set(stat, all);
    }
    const now = lines.get(id)?.[stat] ?? 0;
    const value = now + more;
    if (value <= 0) return 0;
    // His own number as it was isn't ahead of him.
    return all.filter((v) => v > value).length + 1;
  };

  const title = playoffs && state.alive.length === 2;
  const logs = new Map<number, LoggedGame[]>();
  const logged = (id: number) => {
    if (!logs.has(id)) logs.set(id, parse<LoggedGame[]>(league.gameLog(id)));
    return logs.get(id)!;
  };
  const logOf = (id: number) => logged(id).map((g) => g.line);
  const latest = Math.max(-1, ...scores.map((g) => g[0]));

  return {
    sides,
    men,
    teams: teams.map((t) => {
      const [city, nick] = split(t.name);
      const s = standings.find((x) => x.team === t.id);
      const r = /^([WL])(\d+)$/.exec(s?.streak ?? "");
      return { id: t.id, city, nick, division: t.division, wins: s?.wins ?? 0, losses: s?.losses ?? 0, ties: s?.ties ?? 0, streak: r ? (r[1] === "W" ? 1 : -1) * Number(r[2]) : 0, pointsFor: s?.points_for ?? 0, pointsAgainst: s?.points_against ?? 0 };
    }),
    week: state.week + 1,
    weeks: state.weeks,
    playoffs,
    round: playoffs ? state.label : "",
    title,
    divisional: teams[home].division === teams[away].division,
    met: sides[0].results.filter((r) => r.opponent === away),
    underway: scores.length > 0,
    rank,
    rate: readRates(lines, (id) => groupOf(names[String(id)]?.[2] ?? "")),
    odds: oddsOf(sides, title, state.week),
    lastGame: (id) => logOf(id).at(-1) ?? null,
    back: (id) => {
      const all = logged(id);
      let n = 0;
      while (n < all.length && all[all.length - 1 - n].hurt) n++;
      return n;
    },
    games: (id) => logOf(id).filter((l): l is PlayerLine => l !== null),
    lately: scores.filter((g) => g[0] === latest && g[1] === null).map(([, , h, a, s]) => [h, a, s]),
    draft: readDraft(parse<DraftView>(league.draft()), names, lines),
    honored: new Map((honors?.league ?? []).filter(([award, id]) => id in names && award !== "Kicker").map(([award, id]) => [id, award === "Offense" ? "Offense" : "Defense"])),
  };
}

/** A number, and its rank in the league (1 the best) out of how many. */
export type Fact = { value: number; rank: number; of: number };
type Totals = { games: number; for: Record<string, number>; against: Record<string, number> };
const per = (a: number | undefined, b: number | undefined): number => (b ? (a ?? 0) / b : 0);
const snaps = (s: Record<string, number>) => (s.pass_attempts ?? 0) + (s.sacks ?? 0) + (s.rushes ?? 0);
const gained = (s: Record<string, number>) => (s.pass_yards ?? 0) + (s.rush_yards ?? 0) - (s.sack_yards ?? 0);
/** A team's season by the play: [the number, is more of it better?]. */
const FACTS = {
  scoring: [(t: Totals) => per(t.for.points, t.games), true],
  allowed: [(t: Totals) => per(t.against.points, t.games), false],
  play: [(t: Totals) => per(gained(t.for), snaps(t.for)), true],
  playAllowed: [(t: Totals) => per(gained(t.against), snaps(t.against)), false],
  third: [(t: Totals) => 100 * per(t.for.third_conversions, t.for.third_downs), true],
  thirdAllowed: [(t: Totals) => 100 * per(t.against.third_conversions, t.against.third_downs), false],
  red: [(t: Totals) => 100 * per(t.for.red_zone_tds, t.for.red_zone_trips), true],
  redAllowed: [(t: Totals) => 100 * per(t.against.red_zone_tds, t.against.red_zone_trips), false],
  margin: [(t: Totals) => (t.against.interceptions ?? 0) + (t.against.fumbles_lost ?? 0) - (t.for.interceptions ?? 0) - (t.for.fumbles_lost ?? 0), true],
  sacks: [(t: Totals) => t.against.sacks ?? 0, true],
  sacked: [(t: Totals) => t.for.sacks ?? 0, false],
  carry: [(t: Totals) => per(t.for.rush_yards, t.for.rushes), true],
  carryAllowed: [(t: Totals) => per(t.against.rush_yards, t.against.rushes), false],
  drive: [(t: Totals) => per(t.for.points, t.for.drives), true],
} as const satisfies Record<string, readonly [(t: Totals) => number, boolean]>;
export type FactName = keyof typeof FACTS;

function readFacts(all: Totals[]): (team: number) => Partial<Record<FactName, Fact>> {
  return (team) => {
    if ((all[team]?.games ?? 0) < 3) return {};
    return Object.fromEntries(
      Object.entries(FACTS).map(([name, [get, more]]) => {
        const value = get(all[team]);
        return [name, { value, rank: all.filter((t) => (more ? get(t) > value + 1e-9 : get(t) < value - 1e-9)).length + 1, of: all.length }];
      }),
    );
  };
}

/** What the tape says of a player, over his season: [whose it is, of what, out of what, how many of those it takes, is more of it better?]. */
const RATES = {
  perAttempt: [["QB"], "pass_yards", "pass_attempts", 60, true],
  accuracy: [["QB"], "completions", "pass_attempts", 60, true],
  perCarry: [["RB"], "rush_yards", "rushes", 35, true],
  afterContact: [["RB"], "after_contact", "rushes", 35, true],
  perCatch: [["WR", "TE"], "receiving_yards", "receptions", 12, true],
  afterCatch: [["WR", "TE", "RB"], "yards_after_catch", "receptions", 12, true],
  hands: [["WR", "TE"], "receptions", "targets", 18, true],
  pressure: [["DL", "LB"], "pressures", "pass_rushes", 45, true],
  burned: [["CB", "S", "LB"], "cover_yards", "cover_targets", 15, false],
  caughtOn: [["CB", "S"], "cover_catches", "cover_targets", 15, false],
  blocking: [["OL"], "pressures_allowed", "pass_blocks", 70, false],
} as const satisfies Record<string, readonly [readonly string[], string, string, number, boolean]>;
export type RateName = keyof typeof RATES;

function readRates(lines: Map<number, PlayerLine>, group: (id: number) => string): Desk["rate"] {
  const sorted = new Map<RateName, { id: number; value: number }[]>();
  const of = (l: PlayerLine, stat: string) => (stat === "after_contact" ? (l.rush_yards ?? 0) - (l.rush_before ?? 0) : (l[stat] ?? 0));
  return (id, what) => {
    let all = sorted.get(what);
    if (!all) {
      const [groups, stat, out, least, more] = RATES[what];
      all = [...lines.values()]
        .filter((l) => (groups as readonly string[]).includes(group(l.id)) && (l[out] ?? 0) >= least)
        .map((l) => ({ id: l.id, value: of(l, stat) / l[out] }))
        .sort((a, z) => (more ? z.value - a.value : a.value - z.value));
      sorted.set(what, all);
    }
    const at = all.findIndex((x) => x.id === id);
    return at < 0 ? null : { value: all[at].value, rank: at + 1, of: all.length };
  };
}

/** One player's draft, looked back on: everybody at his position, in the order they went. */
export type Class = {
  /** Which of them he was, from 0. */
  at: number;
  peers: { id: number; name: string; team: number; pick: number; ovr: number; value: number }[];
  /** What they're compared by: a stat of the season's, or "" for how good they are. */
  by: string;
};
export type DraftBook = {
  rounds: number;
  picks: number;
  /** A team's grade on draft day, and its place among them all (1 the best). */
  grades: Map<number, { grade: string; place: number; of: number }>;
  class: (id: number) => Class | null;
};
/** What each position's draft picks are measured by, as it's said. */
const MEASURE: Record<string, [string, string]> = { QB: ["pass_yards", "passing yards"], RB: ["rush_yards", "rushing yards"], WR: ["receiving_yards", "receiving yards"], TE: ["receiving_yards", "receiving yards"], DL: ["sacks", "sacks"], LB: ["tackles", "tackles"], CB: ["passes_defended", "passes broken up"], S: ["tackles", "tackles"] };

function readDraft(d: DraftView, names: Names, lines: Map<number, PlayerLine>): DraftBook {
  const picks = d.picks.filter((p) => p.player in names);
  const grades = new Map((d.grades ?? []).map((g, k, all) => [g.team, { grade: g.grade, place: k + 1, of: all.length }]));
  const played = [...lines.values()].reduce((n, l) => Math.max(n, l.games), 0);
  return {
    rounds: d.rounds,
    picks: picks.length,
    grades,
    class: (id) => {
      const group = names[String(id)] && groupOf(names[String(id)][2]);
      if (!group || !picks.some((p) => p.player === id)) return null;
      const [stat, by] = played >= 3 ? (MEASURE[group] ?? ["", ""]) : ["", ""];
      const peers = picks
        .filter((p) => groupOf(names[String(p.player)][2]) === group)
        .sort((a, z) => a.overall - z.overall)
        .map((p) => {
          const [name, , , , ovr] = names[String(p.player)];
          return { id: p.player, name, team: p.team, pick: p.overall, ovr, value: stat ? (lines.get(p.player)?.[stat] ?? 0) : ovr };
        });
      return { at: peers.findIndex((p) => p.id === id), peers, by };
    },
  };
}

/** Who plays because `gone` can't: of the healthy men at his position, the ones who wouldn't start with everybody well. */
export function standIn(side: Side, men: Map<number, Man>, gone: Man): Man | null {
  const out = side.missing.filter((p) => p.group === gone.group);
  const n = side.depth.starters[gone.group] ?? 1;
  const playing = (side.depth.order[gone.group] ?? []).map((id) => men.get(id)).filter((m): m is Man => !!m && m.out === 0).slice(0, n);
  return playing[n - out.length + out.findIndex((p) => p.id === gone.id)] ?? null;
}

/** Whether a hurt player would start: he's better than the worst healthy starter at his position. */
function starterBefore(p: Man, depth: DepthView, men: Map<number, Man>): boolean {
  const order = depth.order[p.group] ?? [];
  const n = depth.starters[p.group] ?? 1;
  const playing = order.map((id) => men.get(id)).filter((m): m is Man => !!m && m.out === 0).slice(0, n);
  return order.slice(0, n).includes(p.id) || playing.length < n || p.ovr > Math.min(...playing.map((m) => m.ovr));
}

export type { GameResult, PlayerLine };
