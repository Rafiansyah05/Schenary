"use client";

import { useState } from "react";
import { deleteRoutine, saveRoutine } from "@/lib/data";
import type { Routine, RoutineInput } from "@/lib/types";
import { DayChips } from "./day-chips";
import { SheetForm } from "./sheet-form";

const EMPTY: RoutineInput = { title: "", weekdays: [], start_time: "08:00", duration_min: 60, priority: 2 };

type Props = { routine?: Routine; onClose: () => void };

export function RoutineSheet({ routine, onClose }: Props) {
  const [input, setInput] = useState<RoutineInput>(() => {
    const { title, weekdays, start_time, duration_min, priority } = routine ?? EMPTY;
    return { title, weekdays, start_time: start_time.slice(0, 5), duration_min, priority };
  });

  function check() {
    if (!input.title.trim()) return "Isi namanya dulu.";
    if (input.weekdays.length === 0) return "Pilih minimal satu hari.";
    if (!input.start_time) return "Isi jam mulai.";
    return input.duration_min >= 1 && input.duration_min <= 720 ? null : "Durasi harus 1 sampai 720 menit.";
  }

  return (
    <SheetForm
      title={routine ? "Ubah rutinitas" : "Rutinitas baru"}
      check={check}
      save={() => saveRoutine(routine?.id, input)}
      remove={routine && (() => deleteRoutine(routine.id))}
      confirmsRemoval
      onClose={onClose}
    >
      <label className="flex flex-col gap-1.5 text-[13px] text-ink-2">
        Nama
        <input
          className="field placeholder:text-ink-2"
          value={input.title}
          maxLength={200}
          placeholder="Misalnya olahraga"
          onChange={(event) => setInput({ ...input, title: event.target.value })}
        />
      </label>
      <DayChips legend="Hari" days={input.weekdays} onChange={(weekdays) => setInput({ ...input, weekdays })} />
      <div className="grid grid-cols-2 gap-4">
        <label className="flex min-w-0 flex-col gap-1.5 text-[13px] text-ink-2">
          Jam mulai
          <input
            type="time"
            className="field tabular"
            value={input.start_time}
            onChange={(event) => setInput({ ...input, start_time: event.target.value })}
          />
        </label>
        <label className="flex min-w-0 flex-col gap-1.5 text-[13px] text-ink-2">
          Durasi (menit)
          <input
            type="number"
            inputMode="numeric"
            className="field tabular"
            value={input.duration_min || ""}
            onChange={(event) => setInput({ ...input, duration_min: Math.trunc(Number(event.target.value)) })}
          />
        </label>
      </div>
    </SheetForm>
  );
}
