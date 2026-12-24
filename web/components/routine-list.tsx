"use client";

import { useState } from "react";
import { routinesData } from "@/lib/data";
import { showDays } from "@/lib/hours";
import { useResource } from "@/lib/resource";
import { duration } from "@/lib/time";
import type { Routine } from "@/lib/types";
import { Failure, Skeleton } from "./feedback";
import { RoutineSheet } from "./routine-sheet";

function repeats({ month_day, weekdays }: Routine) {
  if (month_day) return `Tiap tanggal ${month_day}`;
  return weekdays.length === 7 ? "Tiap hari" : showDays(weekdays);
}

export function RoutineList() {
  const { data: routines, error } = useResource(routinesData);
  const [editing, setEditing] = useState<Routine | "new" | null>(null);

  return (
    <>
      {error && <Failure message={error} onRetry={routinesData.refresh} />}
      {!routines && !error && <Skeleton label="Memuat rutinitas" />}
      {routines?.length === 0 && (
        <p className="py-6 text-ink-2">Belum ada rutinitas. Contoh: olahraga tiap Senin jam 6 pagi, atau bayar langganan tiap tanggal 25.</p>
      )}
      {routines && routines.length > 0 && (
        <ul className="mb-4 flex flex-col gap-3">
          {routines.map((routine) => (
            <li key={routine.id}>
              <button
                type="button"
                className="w-full rounded-card border border-line bg-surface px-4 py-3.5 text-left hover:bg-surface-2 active:opacity-80"
                onClick={() => setEditing(routine)}
              >
                <span className="block text-base font-medium break-words">{routine.title}</span>
                <span className="tabular flex flex-wrap items-center gap-x-3 text-[13px] text-ink-2">
                  <span>{repeats(routine)}</span>
                  <span>{routine.start_time.slice(0, 5).replace(":", ".")}</span>
                  <span>{duration(routine.duration_min)}</span>
                </span>
              </button>
            </li>
          ))}
        </ul>
      )}
      {routines && (
        <button type="button" className="secondary px-6" onClick={() => setEditing("new")}>
          Tambah rutinitas
        </button>
      )}
      {editing && (
        <RoutineSheet routine={editing === "new" ? undefined : editing} onClose={() => setEditing(null)} />
      )}
    </>
  );
}
