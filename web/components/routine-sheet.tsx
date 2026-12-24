"use client";

import { useState } from "react";
import { deleteRoutine, saveRoutine } from "@/lib/data";
import { today } from "@/lib/time";
import type { Routine, RoutineInput } from "@/lib/types";
import { DayChips } from "./day-chips";
import { SheetForm } from "./sheet-form";

const EMPTY: RoutineInput = {
  title: "",
  weekdays: [],
  month_day: null,
  start_time: "08:00",
  duration_min: 60,
  priority: 2,
};

type Props = { routine?: Routine; onClose: () => void };

export function RoutineSheet({ routine, onClose }: Props) {
  const [input, setInput] = useState<RoutineInput>(() => {
    const { title, weekdays, month_day, start_time, duration_min, priority } = routine ?? EMPTY;
    return { title, weekdays, month_day: month_day ?? null, start_time: start_time.slice(0, 5), duration_min, priority };
  });
  const monthly = input.month_day !== null;

  function check() {
    if (!input.title.trim()) return "Isi namanya dulu.";
    if (input.month_day !== null && (input.month_day < 1 || input.month_day > 31)) return "Tanggal harus 1 sampai 31.";
    if (!monthly && input.weekdays.length === 0) return "Pilih minimal satu hari.";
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
      <fieldset>
        <legend className="mb-1.5 text-[13px] text-ink-2">Berulang</legend>
        <div className="grid grid-cols-2 gap-1.5">
          <label className="chip">
            <input
              type="radio"
              name="repeat"
              className="sr-only"
              checked={!monthly}
              onChange={() => setInput({ ...input, month_day: null })}
            />
            Mingguan
          </label>
          <label className="chip">
            <input
              type="radio"
              name="repeat"
              className="sr-only"
              checked={monthly}
              onChange={() => setInput({ ...input, month_day: Number(today().slice(8)) })}
            />
            Bulanan
          </label>
        </div>
      </fieldset>
      {input.month_day === null ? (
        <DayChips legend="Hari" days={input.weekdays} onChange={(weekdays) => setInput({ ...input, weekdays })} />
      ) : (
        <label className="flex flex-col gap-1.5 text-[13px] text-ink-2">
          Tanggal
          <input
            type="number"
            inputMode="numeric"
            className="field tabular"
            value={input.month_day || ""}
            onChange={(event) => setInput({ ...input, month_day: Math.trunc(Number(event.target.value)) })}
          />
          {input.month_day > 28 && <span>Di bulan yang lebih pendek, jatuh di hari terakhirnya.</span>}
        </label>
      )}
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
