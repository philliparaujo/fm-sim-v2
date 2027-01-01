// What each page was left on: its tab, filters, sort and team, so that
// leaving it and coming back (or opening it from somewhere else) changes
// nothing. A page keeps its choices in one object, `keep("players", () =>
// ({ cat: "passing", team: -1 }))`, made the first time and handed back
// after that; the keys are the pages'. They last as long as the run is
// open: another run starts them over (`forget`).

const pages = new Map<string, object>();

export function keep<T extends object>(page: string, start: () => T): T {
  const was = pages.get(page);
  if (was) return was as T;
  const fresh = $state(start());
  pages.set(page, fresh);
  return fresh;
}

export function forget() {
  pages.clear();
}
