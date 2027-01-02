// Makes the crowd's loops (`crowd.ts`) out of the way of the game: it takes a second or two.
import { crowd, type Kind } from "./crowd";

self.onmessage = (e: MessageEvent<{ kinds: Kind[]; rate: number; seconds: number }>) => {
  const { kinds, rate, seconds } = e.data;
  for (const kind of kinds) {
    const [left, right] = crowd(kind, rate, seconds, Math.random);
    self.postMessage({ kind, left, right }, { transfer: [left.buffer, right.buffer] });
  }
};
