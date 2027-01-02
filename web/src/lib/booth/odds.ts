// What a bookmaker would say before the game: who's favored and by how
// much, and how many points there'll be. The numbers are fitted to 4,000
// simulated games, so they come out about right half the time, as they
// should. Michaels is careful never to say what they're for.

import type { Side } from "./desk.ts";

export type Odds = {
  /** The side that's favored (0 home, 1 away), or -1 for a pick'em. */
  favorite: -1 | 0 | 1;
  /** By this many, and the two of them together: always a half, so there are no ties. */
  spread: number;
  total: number;
};

/** What the home field is worth. */
const HOME = 1.95;

export function oddsOf([home, away]: [Side, Side], neutral: boolean, week: number): Odds {
  const played = (s: Side) => s.wins + s.losses + s.ties;
  const n = Math.min(played(home), played(away));
  const per = (s: Side, x: number) => x / Math.max(1, played(s));
  const gap = home.ovr - away.ovr;
  const net = (s: Side) => per(s, s.pointsFor - s.pointsAgainst);
  const margin = (neutral ? 0 : HOME) + (n >= 3 ? 1.91 * gap + 0.174 * (net(home) - net(away)) : 2.26 * gap);
  const attack = home.offense + away.offense - 130;
  const defend = home.defense + away.defense - 130;
  const points = (s: Side) => per(s, s.pointsFor + s.pointsAgainst);
  const sum = n >= 4 ? 25.6 + 0.637 * attack - 0.324 * defend + (0.342 * (points(home) + points(away))) / 2 : 39 + 0.857 * attack - 0.364 * defend;
  // What the public thinks of it moves it a little.
  const mood = ((home.id * 31 + away.id * 17 + week * 7) % 5) - 2;
  const size = Math.abs(margin);
  return { favorite: size < 1 ? -1 : margin > 0 ? 0 : 1, spread: size < 1 ? 0 : Math.floor(size) + 0.5, total: Math.floor(sum + 0.6 * mood) + 0.5 };
}

/** "4 and a half". */
export const half = (x: number): string => (x < 1 ? "half a point" : `${Math.floor(x)} and a half`);
/** Has the favorite covered, at this score? null if there isn't one. */
export const covers = (o: Odds, score: [number, number]): boolean | null => {
  if (o.favorite < 0) return null;
  const k = o.favorite === 0 ? 0 : 1;
  return score[k] - score[1 - k] > o.spread;
};
