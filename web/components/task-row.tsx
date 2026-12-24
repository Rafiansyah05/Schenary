"use client";

import { setTaskStatus } from "@/lib/data";
import type { Task } from "@/lib/types";
import { DoneIcon } from "./icons";
import { TaskMeta } from "./task-meta";

type Props = { task: Task; onEdit: (task: Task) => void };

export function TaskRow({ task, onEdit }: Props) {
  const done = task.status === "done";

  return (
    <li className="flex items-stretch rounded-card border border-line bg-surface">
      <button
        type="button"
        role="checkbox"
        aria-checked={done}
        aria-label={`Selesai: ${task.title}`}
        className="group flex w-14 shrink-0 items-center justify-center rounded-l-card"
        onClick={() => void setTaskStatus(task.id, done ? "active" : "done")}
      >
        <span
          className={`flex size-6 items-center justify-center rounded-md border-2 ${
            done
              ? "border-green bg-green text-on-green"
              : "border-ink-3 text-transparent group-hover:border-green group-hover:text-green group-active:bg-surface-2"
          }`}
        >
          <DoneIcon />
        </span>
      </button>
      {done ? (
        <div className="min-w-0 flex-1 py-3.5 pr-4">
          <span className="block font-medium break-words text-ink-2">{task.title}</span>
        </div>
      ) : (
        <button
          type="button"
          className="min-w-0 flex-1 rounded-r-card py-3.5 pr-4 text-left hover:bg-surface-2 active:opacity-80"
          onClick={() => onEdit(task)}
        >
          <span className="block text-base font-medium break-words">{task.title}</span>
          <TaskMeta task={task} />
        </button>
      )}
    </li>
  );
}
