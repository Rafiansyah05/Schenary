"use client";

import { type FormEvent, useState } from "react";
import { messageOf } from "@/lib/api";
import { deleteTask, saveTask } from "@/lib/data";
import { dayOf, fromInput, isPast, toInput } from "@/lib/time";
import type { Task } from "@/lib/types";

const PRIORITIES = [
  { value: 1, label: "Penting" },
  { value: 2, label: "Biasa" },
  { value: 3, label: "Santai" },
];

function scheduleProblem(start: string | null, due: string | null, minutes: number) {
  if (!start) return null;
  if (isPast(start)) return "Jam mulainya sudah lewat.";
  const late = due && Date.parse(start) + minutes * 60_000 > Date.parse(due);
  return late ? "Jadwalnya melewati deadline. Majukan jamnya atau ubah deadline." : null;
}

function firstDayProblem(first: string | null, start: string | null, due: string | null) {
  if (!first) return null;
  if (due && dayOf(due) < first) return "Tanggal mulainya setelah deadline.";
  return start && dayOf(start) < first ? "Jadwalnya masih sebelum tanggal mulai. Ubah juga jadwal mulainya." : null;
}

type Props = { task: Task; onClose: () => void };

export function TaskForm({ task, onClose }: Props) {
  const [saving, setSaving] = useState(false);
  const [confirming, setConfirming] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const routine = task.routine_id !== null;
  const planned = toInput(task.fixed_start ?? task.scheduled_at);

  async function onSubmit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    const form = new FormData(event.currentTarget);
    const start = String(form.get("start"));
    const moved = start !== planned;
    const fixed_start = fromInput(start);
    const due_at = routine ? null : fromInput(String(form.get("due")));
    const starts_on = String(form.get("first") ?? "") || null;
    const delayed = !routine && starts_on !== (task.starts_on ?? null);
    const duration_min = Number(form.get("duration"));
    const problem =
      (moved ? scheduleProblem(fixed_start, due_at, duration_min) : null) ??
      firstDayProblem(starts_on, delayed ? (moved ? fixed_start : task.fixed_start) : null, due_at);
    setError(problem);
    if (problem) return;
    setSaving(true);
    try {
      await saveTask(task.id, {
        title: String(form.get("title")),
        ...(!routine && { due_at }),
        ...(moved && { fixed_start }),
        ...(delayed && { starts_on }),
        duration_min,
        priority: Number(form.get("priority")),
      });
      onClose();
    } catch (cause) {
      setError(messageOf(cause));
      setSaving(false);
    }
  }

  function onDelete() {
    if (!confirming) {
      setConfirming(true);
      return;
    }
    void deleteTask(task.id);
    onClose();
  }

  return (
    <form onSubmit={onSubmit} className="flex min-h-0 grow flex-col">
      <div className="flex min-h-0 grow flex-col gap-4 overflow-y-auto px-5 pt-3 pb-1">
        {routine && (
          <p className="text-ink-2">Perubahan ini hanya untuk satu hari. Untuk semua hari, ubah di Rutinitas.</p>
        )}
        <label className="flex flex-col gap-1.5 text-[13px] text-ink-2">
          Judul
          <input name="title" className="field" defaultValue={task.title} maxLength={200} required />
        </label>
        <div className="grid grid-cols-1 gap-4 min-[480px]:grid-cols-2">
          <label className="flex min-w-0 flex-col gap-1.5 text-[13px] text-ink-2">
            Jadwal mulai
            <input name="start" type="datetime-local" className="field tabular" defaultValue={planned} />
          </label>
          {!routine && (
            <label className="flex min-w-0 flex-col gap-1.5 text-[13px] text-ink-2">
              Deadline (opsional)
              <input name="due" type="datetime-local" className="field tabular" defaultValue={toInput(task.due_at)} />
            </label>
          )}
        </div>
        {!routine && (
          <label className="flex flex-col gap-1.5 text-[13px] text-ink-2">
            Baru dimulai tanggal (opsional)
            <input name="first" type="date" className="field tabular" defaultValue={task.starts_on ?? ""} />
          </label>
        )}
        <label className="flex flex-col gap-1.5 text-[13px] text-ink-2">
          Durasi (menit)
          <input
            name="duration"
            type="number"
            inputMode="numeric"
            min={1}
            max={6000}
            className="field tabular"
            defaultValue={task.duration_min}
            required
          />
        </label>
        <fieldset>
          <legend className="mb-1.5 text-[13px] text-ink-2">Prioritas</legend>
          <div className="grid grid-cols-3 gap-2">
            {PRIORITIES.map(({ value, label }) => (
              <label
                key={value}
                className="chip"
              >
                <input
                  type="radio"
                  name="priority"
                  value={value}
                  defaultChecked={task.priority === value}
                  className="sr-only"
                />
                {label}
              </label>
            ))}
          </div>
        </fieldset>
      </div>
      <div className="shrink-0 px-5 pt-3 pb-[max(20px,env(safe-area-inset-bottom))]">
        {error && (
          <p role="alert" className="mb-3 text-danger">
            {error}
          </p>
        )}
        <div className="flex items-center justify-between gap-3">
          <button type="button" className="quiet -ml-3 text-danger hover:text-danger" onClick={onDelete}>
            {confirming ? (routine ? "Yakin lewati?" : "Yakin hapus?") : routine ? "Lewati sekali" : "Hapus"}
          </button>
          <button type="submit" className="primary px-6" disabled={saving}>
            {saving ? "Menyimpan" : "Simpan"}
          </button>
        </div>
      </div>
    </form>
  );
}
