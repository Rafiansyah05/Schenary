import { useSyncExternalStore } from "react";
import { createStore } from "./store";

type Notice = { text: string; failed: boolean };

const DURATION_MS = 6000;
const current = createStore<Notice | null>(null);
let timer: ReturnType<typeof setTimeout> | undefined;

export function notify(text: string, failed = false) {
  clearTimeout(timer);
  current.set({ text, failed });
  timer = setTimeout(() => current.set(null), DURATION_MS);
}

export function useNotice() {
  return useSyncExternalStore(current.subscribe, current.get, () => null);
}
