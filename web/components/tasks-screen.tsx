"use client";

import { useState } from "react";
import { type TaskList, lists } from "@/lib/data";
import { useResource } from "@/lib/resource";
import { Failure, Skeleton } from "./feedback";
import { useOverlays } from "./overlays";
import { RoutineList } from "./routine-list";
import { Screen } from "./screen";
import { TaskRow } from "./task-row";

const EMPTY: Record<TaskList, string> = {
  active: "Belum ada tugas. Tulis satu di bawah.",
  done: "Belum ada yang selesai.",
};

const TABS = [
  { value: "active", label: "Aktif" },
  { value: "routines", label: "Rutinitas" },
  { value: "done", label: "Selesai" },
] as const;

export function TasksScreen() {
  const [tab, setTab] = useState<(typeof TABS)[number]["value"]>("active");

  return (
    <Screen title="Tugas" composer>
      <div className="mb-4 flex gap-6" role="group" aria-label="Daftar">
        {TABS.map(({ value, label }) => (
          <button
            key={value}
            type="button"
            aria-pressed={tab === value}
            onClick={() => setTab(value)}
            className="min-h-11 min-w-11 border-b-2 border-transparent text-ink-2 hover:text-ink active:opacity-70 aria-pressed:border-green aria-pressed:font-medium aria-pressed:text-ink"
          >
            {label}
          </button>
        ))}
      </div>
      {tab === "routines" ? <RoutineList /> : <Tasks list={tab} />}
    </Screen>
  );
}

function Tasks({ list }: { list: TaskList }) {
  const { data, error } = useResource(lists[list]);
  const { editTask } = useOverlays();
  const tasks = data?.filter((task) => list === "done" || !task.routine_id);

  return (
    <>
      {error && <Failure message={error} onRetry={lists[list].refresh} />}
      {!tasks && !error && <Skeleton label="Memuat tugas" />}
      {tasks?.length === 0 && <p className="py-10 text-ink-2">{EMPTY[list]}</p>}
      {tasks && tasks.length > 0 && (
        <ul className="flex flex-col gap-3">
          {tasks.map((task) => (
            <TaskRow key={task.id} task={task} onEdit={editTask} />
          ))}
        </ul>
      )}
    </>
  );
}
