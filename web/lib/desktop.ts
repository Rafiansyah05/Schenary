import { invoke, isTauri } from "@tauri-apps/api/core";
import type { Reminder } from "./types";

export type Shape = "tucked" | "idle" | "compose" | "open" | "agenda" | "answer" | "choices" | "login";

export function setShape(shape: Shape) {
  if (isTauri()) void invoke("shape", { shape });
}

export function showReminder({ title, body }: Reminder) {
  if (isTauri()) void invoke("remind", { title, body });
}
