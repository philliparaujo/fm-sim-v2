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
  record: string;
  /** "Champions", "Lost in the final", "Lost in the semifinals", "Missed the playoffs". */
  finish: string;
  champion: string;
  /** Awards your players won: "MVP: J. Smith (QB)". */
  honors: string[];
  /** Cleared from the hall (kept so the run doesn't enter it again). */
  removed?: boolean;
};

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

export async function listRuns(): Promise<Omit<RunSlot, "data">[]> {
  const all = await request((await store("runs", "readonly")).getAll() as IDBRequest<RunSlot[]>);
  return all
    .map(({ data: _data, ...meta }) => meta)
    .sort((a, b) => b.updated - a.updated);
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
  const runs = await listRuns();
  return runs.reduce((m, r) => Math.max(m, r.id), 0) + 1;
}

async function allHall(): Promise<HallEntry[]> {
  return request((await store("hall", "readonly")).getAll() as IDBRequest<HallEntry[]>);
}

export async function listHall(): Promise<HallEntry[]> {
  return (await allHall()).filter((e) => !e.removed).sort((a, b) => b.date - a.date);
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
