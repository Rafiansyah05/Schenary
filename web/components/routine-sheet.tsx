"use client";

import { useState } from "react";
import { deleteRoutine, saveRoutine } from "@/lib/data";
import { WEEKDAYS } from "@/lib/hours";
import { today } from "@/lib/time";
import type { Routine } from "@/lib/types";
import { DayChips } from "./day-chips";
import { SheetForm } from "./sheet-form";

const REPEATS = [
  { value: "daily", label: "Harian" },
  { value: "weekly", label: "Mingguan" },
  { value: "monthly", label: "Bulanan" },
] as const;

type Repeat = (typeof REPEATS)[number]["value"];

const EVERY_DAY = WEEKDAYS.map(({ value }) => value);

const EMPTY = { title: "", start_time: "15:00", duration_min: 60, priority: 2 };

type Props = { routine?: Routine; onClose: () => void };

export function RoutineSheet({ routine, onClose }: Props) {
  const [repeat, setRepeat] = useState<Repeat>(() => {
    if (!routine) return "weekly";
    if (routine.month_day) return "monthly";
    return routine.weekdays.length === EVERY_DAY.length ? "daily" : "weekly";
  });
  const [days, setDays] = useState(() => routine?.weekdays ?? []);
  const [date, setDate] = useState(() => routine?.month_day ?? Number(today().slice(8)));
  const [input, setInput] = useState(() => {
    const { title, start_time, duration_min, priority } = routine ?? EMPTY;
    return { title, start_time: start_time.slice(0, 5), duration_min, priority };
  });

  function check() {
    if (!input.title.trim()) return "Isi namanya dulu.";
    if (repeat === "monthly" && (date < 1 || date > 31)) return "Tanggal harus 1 sampai 31.";
    if (repeat === "weekly" && days.length === 0) return "Pilih minimal satu hari.";
    if (!input.start_time) return "Isi jam mulai.";
    return input.duration_min >= 1 && input.duration_min <= 720 ? null : "Durasi harus 1 sampai 720 menit.";
  }

  function save() {
    const weekdays = { daily: EVERY_DAY, weekly: days, monthly: [] }[repeat];
    return saveRoutine(routine?.id, { ...input, weekdays, month_day: repeat === "monthly" ? date : null });
  }

  return (
    <SheetForm
      title={routine ? "Ubah rutinitas" : "Rutinitas baru"}
      check={check}
      save={save}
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
        <div className="grid grid-cols-3 gap-1.5">
          {REPEATS.map(({ value, label }) => (
            <label key={value} className="chip">
              <input
                type="radio"
                name="repeat"
                className="sr-only"
                checked={repeat === value}
                onChange={() => setRepeat(value)}
              />
              {label}
            </label>
          ))}
        </div>
      </fieldset>
      {repeat === "weekly" && <DayChips legend="Hari" days={days} onChange={setDays} />}
      {repeat === "monthly" && (
        <label className="flex flex-col gap-1.5 text-[13px] text-ink-2">
          Tanggal
          <input
            type="number"
            inputMode="numeric"
            className="field tabular"
            value={date || ""}
            onChange={(event) => setDate(Math.trunc(Number(event.target.value)))}
          />
          {date > 28 && <span>Di bulan yang lebih pendek, jatuh di hari terakhirnya.</span>}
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
