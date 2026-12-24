import { useEffect, useSyncExternalStore } from "react";
import { messageOf } from "./api";

type State<T> = { data: T | null; error: string | null };

const PREFIX = "schenary.";
const resources = new Set<{ inUse: () => boolean; refresh: () => Promise<void>; reset: () => void }>();

export function createResource<T>(load: () => Promise<T>, cacheKey?: string) {
  const empty: State<T> = { data: null, error: null };
  const storageKey = cacheKey && `${PREFIX}${cacheKey}`;
  const listeners = new Set<() => void>();
  let state = empty;
  let latest = 0;

  function set(next: State<T>) {
    state = next;
    if (storageKey && next.data) localStorage.setItem(storageKey, JSON.stringify(next.data));
    listeners.forEach((listener) => listener());
  }

  const resource = {
    subscribe(listener: () => void) {
      listeners.add(listener);
      return () => {
        listeners.delete(listener);
      };
    },
    get: () => state,
    getEmpty: () => empty,
    inUse: () => listeners.size > 0,
    replace(data: T | null) {
      latest += 1;
      set({ data, error: null });
    },
    restore() {
      const cached = storageKey && localStorage.getItem(storageKey);
      if (!cached || state.data) return;
      try {
        set({ data: JSON.parse(cached) as T, error: null });
      } catch {
        localStorage.removeItem(storageKey);
      }
    },
    async refresh() {
      latest += 1;
      const turn = latest;
      try {
        const data = await load();
        if (turn === latest) set({ data, error: null });
      } catch (error) {
        if (turn === latest) set({ ...state, error: messageOf(error) });
      }
    },
    reset() {
      latest += 1;
      state = empty;
    },
  };
  resources.add(resource);
  return resource;
}

export type Resource<T> = ReturnType<typeof createResource<T>>;

export async function refreshVisible() {
  await Promise.all([...resources].filter(({ inUse }) => inUse()).map(({ refresh }) => refresh()));
}

export function forgetEverything() {
  resources.forEach(({ reset }) => reset());
  Object.keys(localStorage)
    .filter((key) => key.startsWith(PREFIX))
    .forEach((key) => localStorage.removeItem(key));
}

export function useResource<T>(resource: Resource<T>, everyMs?: number) {
  useEffect(() => {
    const refresh = () => {
      if (document.visibilityState === "visible") void resource.refresh();
    };
    resource.restore();
    refresh();
    document.addEventListener("visibilitychange", refresh);
    const timer = everyMs ? setInterval(refresh, everyMs) : undefined;
    return () => {
      document.removeEventListener("visibilitychange", refresh);
      clearInterval(timer);
    };
  }, [resource, everyMs]);

  return useSyncExternalStore(resource.subscribe, resource.get, resource.getEmpty);
}
