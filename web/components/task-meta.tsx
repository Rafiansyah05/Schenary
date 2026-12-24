import { duration, isPast, moment, momentInline } from "@/lib/time";
import type { Task } from "@/lib/types";
import { LateIcon } from "./icons";

export function TaskMeta({ task }: { task: Task }) {
  const overdue = task.due_at !== null && isPast(task.due_at);

  return (
    <span className="tabular flex flex-wrap items-center gap-x-3 text-[13px] text-ink-2">
      {task.scheduled_at ? <span>{moment(task.scheduled_at)}</span> : <Warning text="Belum terjadwal" />}
      <span>{duration(task.duration_min)}</span>
      {task.due_at &&
        !task.routine_id &&
        (overdue ? (
          <Warning text={`Lewat deadline ${momentInline(task.due_at)}`} />
        ) : (
          <span>Deadline {momentInline(task.due_at)}</span>
        ))}
      {task.miss_count > 0 && <Warning text={`Terlewat ${task.miss_count} kali`} />}
    </span>
  );
}

function Warning({ text }: { text: string }) {
  return (
    <span className="inline-flex items-center gap-1 text-warning">
      <LateIcon />
      {text}
    </span>
  );
}
