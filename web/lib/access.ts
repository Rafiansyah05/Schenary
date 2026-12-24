import { useEffect, useSyncExternalStore } from "react";
import { SESSION_KEY, access, checkAccess } from "./auth";
import { forgetEverything } from "./resource";

export function useAccess() {
  const state = useSyncExternalStore(access.subscribe, access.get, () => "checking" as const);

  useEffect(() => {
    const onStorage = (event: StorageEvent) => {
      if (event.key === SESSION_KEY || event.key === null) checkAccess();
    };
    checkAccess();
    window.addEventListener("storage", onStorage);
    return () => window.removeEventListener("storage", onStorage);
  }, []);

  useEffect(() => {
    if (state === "out") forgetEverything();
  }, [state]);

  return state;
}
