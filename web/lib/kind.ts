import { showDays } from "./hours";
import type { Routine, Task } from "./types";

export type TaskKind = "task" | "fixed" | "routine";

export function kindOf(task: Task): TaskKind {
  if (task.routine_id) return "routine";
  return !task.due_at && (task.starts_on || task.fixed_start) ? "fixed" : "task";
}

export function repeats({ month_day, weekdays }: Pick<Routine, "month_day" | "weekdays">) {
  return month_day ? `Tiap tanggal ${month_day}` : showDays(weekdays);
}
