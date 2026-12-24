"use client";

import { useState } from "react";
import { type TaskList, lists } from "@/lib/data";
import { useResource } from "@/lib/resource";
import { Failure, Skeleton } from "./feedback";
import { useOverlays } from "./overlays";
import { Screen } from "./screen";
import { TaskRow } from "./task-row";

const TABS: { value: TaskList; label: string; empty: string }[] = [
  { value: "active", label: "Aktif", empty: "Belum ada tugas. Tulis satu di bawah." },
  { value: "done", label: "Selesai", empty: "Belum ada yang selesai." },
];

export function TasksScreen() {
  const [list, setList] = useState<TaskList>("active");
  const { data: tasks, error } = useResource(lists[list]);
  const { editTask } = useOverlays();

  return (
    <Screen title="Tugas" composer>
      <div className="mb-4 flex gap-6" role="group" aria-label="Daftar">
        {TABS.map(({ value, label }) => (
          <button
            key={value}
            type="button"
            aria-pressed={list === value}
            onClick={() => setList(value)}
            className="min-h-11 min-w-11 border-b-2 border-transparent text-ink-2 hover:text-ink active:opacity-70 aria-pressed:border-green aria-pressed:font-medium aria-pressed:text-ink"
          >
            {label}
          </button>
        ))}
      </div>
      {error && <Failure message={error} onRetry={lists[list].refresh} />}
      {!tasks && !error && <Skeleton label="Memuat tugas" />}
      {tasks?.length === 0 && (
        <p className="py-10 text-ink-2">{TABS.find(({ value }) => value === list)?.empty}</p>
      )}
      {tasks && tasks.length > 0 && (
        <ul className="flex flex-col gap-3">
          {tasks.map((task) => (
            <TaskRow key={task.id} task={task} onEdit={editTask} />
          ))}
        </ul>
      )}
    </Screen>
  );
}
