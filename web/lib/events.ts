import { CLIENT_ID, open } from "./api";
import type { Reminder } from "./types";

type Listener = {
  onChange: () => void;
  onReminder?: (reminder: Reminder) => void;
  whileHidden?: boolean;
};

const SILENT_MS = 50_000;
const FIRST_WAIT_MS = 2_000;
const LONGEST_WAIT_MS = 30_000;

function parse(chunk: string) {
  const field = (name: string) =>
    chunk
      .split("\n")
      .find((line) => line.startsWith(`${name}:`))
      ?.slice(name.length + 1)
      .trim();
  return { event: field("event"), data: field("data") };
}

export function listenForChanges({ onChange, onReminder, whileHidden = false }: Listener) {
  let connection: AbortController | null = null;
  let retry: ReturnType<typeof setTimeout> | undefined;
  let wait = FIRST_WAIT_MS;
  let interrupted = false;

  async function connect() {
    const current = new AbortController();
    connection = current;
    let silence: ReturnType<typeof setTimeout> | undefined;
    const alive = () => {
      clearTimeout(silence);
      silence = setTimeout(() => current.abort(), SILENT_MS);
    };
    try {
      alive();
      const response = await open("/v1/events", { signal: current.signal });
      if (!response.ok || !response.body) throw new Error("Aliran ditolak");
      const reader = response.body.pipeThrough(new TextDecoderStream()).getReader();
      let buffer = "";
      for (;;) {
        const { done, value } = await reader.read();
        if (done) break;
        alive();
        const chunks = (buffer + value).split("\n\n");
        buffer = chunks.pop() ?? "";
        for (const { event, data } of chunks.map(parse)) {
          if (event === "ready") {
            wait = FIRST_WAIT_MS;
            if (interrupted) onChange();
          } else if (event === "changed" && data !== CLIENT_ID) {
            onChange();
          } else if (event === "notice" && data) {
            onReminder?.(JSON.parse(data) as Reminder);
          }
        }
      }
    } catch {
      wait = Math.min(wait * 2, LONGEST_WAIT_MS);
    }
    clearTimeout(silence);
    if (connection !== current) return;
    interrupted = true;
    retry = setTimeout(() => void connect(), wait);
  }

  function stop() {
    clearTimeout(retry);
    const current = connection;
    connection = null;
    current?.abort();
  }

  function follow() {
    stop();
    interrupted = false;
    if (whileHidden || document.visibilityState === "visible") void connect();
  }

  follow();
  if (whileHidden) return stop;
  document.addEventListener("visibilitychange", follow);
  return () => {
    document.removeEventListener("visibilitychange", follow);
    stop();
  };
}
