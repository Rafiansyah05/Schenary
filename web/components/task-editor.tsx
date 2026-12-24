"use client";

import type { Task } from "@/lib/types";
import { Sheet } from "./sheet";
import { TaskForm } from "./task-form";

type Props = { task: Task; onClose: () => void };

export function TaskEditor({ task, onClose }: Props) {
  return (
    <Sheet title="Ubah tugas" onClose={onClose}>
      <TaskForm task={task} onClose={onClose} />
    </Sheet>
  );
}
