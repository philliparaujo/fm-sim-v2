// Unit scores (`league::units`): how good each team's passing, rushing,
// pass defense, rush defense and special teams have been over the regular
// season, and its offense, defense and whole from those. 50 is the league's
// average, 10 a standard deviation; early on, every score is pulled to 50.
import { ordinal, parse, type Session } from "./league";

type Show = "Percent" | { Number: number };
export type Unit = "Overall" | "Offense" | "Defense" | "PassOffense" | "RushOffense" | "PassDefense" | "RushDefense" | "SpecialTeams";
export type UnitScores = {
  unit: Unit;
  label: string;
  /** Its stats are what it allowed. */
  allowed: boolean;
  /** What the score is made of: `weight` in percent, negative where less is better. */
  stats: { label: string; about: string; weight: number; show: Show }[];
  /** By team. */
  scores: number[];
  ranks: number[];
  /** The league's average in each of `stats`. */
  averages: (number | null)[];
  /** Each team's number, rank and deviations better than average, in the order of `stats`. */
  parts: { value: number | null; rank: number; z: number }[][];
};

export const readUnits = (s: Session): UnitScores[] => parse<UnitScores[]>(s.league.unitScores());

export function showStat(v: number | null, show: Show): string {
  if (v === null) return "–";
  if (show === "Percent") return `${(100 * v).toFixed(1)}%`;
  return v.toFixed(show.Number);
}

/** The units a combined one is made of. */
export const MADE_OF: Partial<Record<Unit, Unit[]>> = {
  Overall: ["Offense", "Defense", "SpecialTeams"],
  Offense: ["PassOffense", "RushOffense"],
  Defense: ["PassDefense", "RushDefense"],
};

export const ABOUT_SCORES =
  "50 is the league's average and 10 a standard deviation, so 60 is about the best sixth of the league. Until a few weeks are played, scores are pulled toward 50.";

/** "3rd of 32". */
export const place = (rank: number, of: number): string => `${ordinal(rank)} of ${of}`;
