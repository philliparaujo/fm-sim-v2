// Saves (1C) and the hall of fame (P5), in IndexedDB.
//
// One slot per run: a run's slot is created when it starts and rewritten
// after every change, so there is nothing to "save" by hand. The database
// is versioned (`DB_VERSION`, for its stores); each run's data carries the
// league's own save version, and a run from another version is listed but
// can't be loaded (`League.load` says why).

const DB_NAME = "fm-sim";
const DB_VERSION = 1;

export type RunSlot = {
  id: number;
  seed: number;
  team: number;
  teamName: string;
  colors: [string, string];
  /** "Week 5", "Draft", "Season over". */
  label: string;
  record: [number, number, number] | null;
  /** How many teams are in the league (missing in older saves: read from `data`). */
  teams?: number;
  updated: number;
  /** `League.save()`. */
  data: string;
};

/** A finished run, for the hall of fame. */
export type HallEntry = {
  id?: number;
  /** The run's save slot: a run enters the hall once. */
  slot: number;
  seed: number;
  date: number;
  teamName: string;
  colors: [string, string];
  /** How many teams were in the league (missing in older entries). */
  teams?: number;
  record: string;
  /** "Champions", "Lost in the final", "Lost in the semifinals", "Missed the playoffs". */
  finish: string;
  champion: string;
  /** Awards your players won: "MVP: J. Smith (QB)". */
  honors: string[];
  /** Cleared from the hall (kept so the run doesn't enter it again). */
  removed?: boolean;
};

/** A finished run's `label`. */
export const FINISHED = "Season over";

/** How good a finish is: 0 for champions, then a step for each round short of it, 9 for missing the playoffs. */
export function finishRank(finish: string): number {
  if (finish === "Champions") return 0;
  if (finish.startsWith("Missed")) return 9;
  const short = [/ final$/, /semifinals|conference championships/, /quarterfinals|divisional/, /wild card/].findIndex((r) => r.test(finish));
  return short < 0 ? 5 : short + 1;
}

/** "12-4-1" as a win rate; −1 with no games. */
export function recordPct(record: string): number {
  const [w = 0, l = 0, t = 0] = record.split(/[-–]/).map(Number);
  return w + l + t > 0 ? (w + t / 2) / (w + l + t) : -1;
}

/** The hall's best seasons first: how far they got, then the record, then the bigger league. */
export const bestFirst = (a: HallEntry, b: HallEntry): number =>
  finishRank(a.finish) - finishRank(b.finish) || recordPct(b.record) - recordPct(a.record) || (b.teams ?? 0) - (a.teams ?? 0) || b.date - a.date;

/** "Today", "Yesterday", "Dec 3", "Dec 3, 2025". */
export function playedOn(ms: number): string {
  const [d, now] = [new Date(ms), new Date()];
  const day = (x: Date) => new Date(x.getFullYear(), x.getMonth(), x.getDate()).getTime();
  const ago = Math.round((day(now) - day(d)) / 86_400_000);
  if (ago === 0) return "Today";
  if (ago === 1) return "Yesterday";
  return d.toLocaleDateString(undefined, { month: "short", day: "numeric", year: d.getFullYear() === now.getFullYear() ? undefined : "numeric" });
}

let opened: Promise<IDBDatabase> | null = null;

function db(): Promise<IDBDatabase> {
  opened ??= new Promise((resolve, reject) => {
    const req = indexedDB.open(DB_NAME, DB_VERSION);
    req.onupgradeneeded = () => {
      const d = req.result;
      if (!d.objectStoreNames.contains("runs")) d.createObjectStore("runs", { keyPath: "id" });
      if (!d.objectStoreNames.contains("hall")) d.createObjectStore("hall", { keyPath: "id", autoIncrement: true });
    };
    req.onsuccess = () => resolve(req.result);
    req.onerror = () => reject(req.error ?? new Error("IndexedDB failed to open"));
  });
  return opened;
}

function request<T>(r: IDBRequest<T>): Promise<T> {
  return new Promise((resolve, reject) => {
    r.onsuccess = () => resolve(r.result);
    r.onerror = () => reject(r.error ?? new Error("IndexedDB request failed"));
  });
}

async function store(name: "runs" | "hall", mode: IDBTransactionMode): Promise<IDBObjectStore> {
  return (await db()).transaction(name, mode).objectStore(name);
}

/** The league's size, from its save. */
function sizeOf(data: string): number | undefined {
  try {
    return (JSON.parse(data) as { teams?: unknown[] }).teams?.length;
  } catch {
    return undefined;
  }
}

/** Every run, the last played first. One at a time: a save is megabytes, and there may be many. */
export async function listRuns(): Promise<Omit<RunSlot, "data">[]> {
  const cursor = (await store("runs", "readonly")).openCursor() as IDBRequest<IDBCursorWithValue | null>;
  const all = await new Promise<Omit<RunSlot, "data">[]>((resolve, reject) => {
    const out: Omit<RunSlot, "data">[] = [];
    cursor.onerror = () => reject(cursor.error ?? new Error("IndexedDB request failed"));
    cursor.onsuccess = () => {
      const at = cursor.result;
      if (!at) return resolve(out);
      const { data, ...meta } = at.value as RunSlot;
      out.push({ ...meta, teams: meta.teams ?? sizeOf(data) });
      at.continue();
    };
  });
  return all.sort((a, b) => b.updated - a.updated);
}

export async function loadRun(id: number): Promise<RunSlot | undefined> {
  return request((await store("runs", "readonly")).get(id) as IDBRequest<RunSlot | undefined>);
}

export async function saveRun(slot: RunSlot): Promise<void> {
  await request((await store("runs", "readwrite")).put(slot));
}

export async function deleteRun(id: number): Promise<void> {
  await request((await store("runs", "readwrite")).delete(id));
}

/** A slot id no run uses yet. */
export async function newSlot(): Promise<number> {
  const ids = (await request((await store("runs", "readonly")).getAllKeys())) as number[];
  return ids.reduce((m, id) => Math.max(m, id), 0) + 1;
}

async function allHall(): Promise<HallEntry[]> {
  return request((await store("hall", "readonly")).getAll() as IDBRequest<HallEntry[]>);
}

/** The hall of fame, the last finished first. `runs`: `listRuns()`. */
export async function listHall(runs: Omit<RunSlot, "data">[]): Promise<HallEntry[]> {
  const all = await allHall();
  // An older entry's league is in its run, if that's still saved.
  const size = (e: HallEntry) => e.teams ?? runs.find((r) => r.id === e.slot && r.seed === e.seed)?.teams;
  return all
    .filter((e) => !e.removed)
    .map((e) => ({ ...e, teams: size(e) }))
    .sort((a, b) => b.date - a.date);
}

/** Takes runs out of the hall: all of them, or the one with `id`. They stay
 * on file, hidden, so a finished run that's reopened doesn't enter again. */
export async function removeHall(id?: number): Promise<void> {
  const gone = (await allHall()).filter((e) => id === undefined || e.id === id);
  const s = await store("hall", "readwrite");
  await Promise.all(gone.map((e) => request(s.put({ ...e, removed: true }))));
}

/** Adds a finished run, once. */
export async function addHall(entry: HallEntry): Promise<void> {
  const all = await allHall();
  if (all.some((e) => e.slot === entry.slot && e.seed === entry.seed)) return;
  await request((await store("hall", "readwrite")).add(entry));
}
