"use client";

import { type FormEvent, useState } from "react";
import { messageOf } from "@/lib/api";
import { deleteTask, saveTask } from "@/lib/data";
import { fromInput, toInput } from "@/lib/time";
import type { Task } from "@/lib/types";
import { Sheet } from "./sheet";

const PRIORITIES = [
  { value: 1, label: "Penting" },
  { value: 2, label: "Biasa" },
  { value: 3, label: "Santai" },
];

type Props = { task: Task; onClose: () => void };

export function TaskEditor({ task, onClose }: Props) {
  const [saving, setSaving] = useState(false);
  const [confirming, setConfirming] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const routine = task.routine_id !== null;

  async function onSubmit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    const form = new FormData(event.currentTarget);
    setSaving(true);
    setError(null);
    try {
      await saveTask(task.id, {
        title: String(form.get("title")),
        ...(!routine && { due_at: fromInput(String(form.get("due"))) }),
        fixed_start: fromInput(String(form.get("start"))),
        duration_min: Number(form.get("duration")),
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
    <Sheet title="Ubah tugas" onClose={onClose}>
      <form
        onSubmit={onSubmit}
        className="flex flex-col gap-4 overflow-y-auto px-5 pt-3 pb-[max(20px,env(safe-area-inset-bottom))]"
      >
        {routine && (
          <p className="text-ink-2">Perubahan ini hanya untuk satu hari. Untuk semua hari, buka Tugas lalu Rutinitas.</p>
        )}
        <label className="flex flex-col gap-1.5 text-[13px] text-ink-2">
          Judul
          <input name="title" className="field" defaultValue={task.title} maxLength={200} required />
        </label>
        <div className="grid gap-4 min-[480px]:grid-cols-2">
          {!routine && (
            <label className="flex min-w-0 flex-col gap-1.5 text-[13px] text-ink-2">
              Deadline (opsional)
              <input name="due" type="datetime-local" className="field tabular" defaultValue={toInput(task.due_at)} />
            </label>
          )}
          <label className="flex min-w-0 flex-col gap-1.5 text-[13px] text-ink-2">
            Jam mulai (opsional)
            <input
              name="start"
              type="datetime-local"
              className="field tabular"
              defaultValue={toInput(task.fixed_start)}
            />
          </label>
        </div>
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
        {error && (
          <p role="alert" className="text-danger">
            {error}
          </p>
        )}
        <div className="flex items-center justify-between gap-3 pt-1">
          <button type="button" className="quiet -ml-3 text-danger hover:text-danger" onClick={onDelete}>
            {confirming ? (routine ? "Yakin lewati?" : "Yakin hapus?") : routine ? "Lewati sekali" : "Hapus"}
          </button>
          <button type="submit" className="primary px-6" disabled={saving}>
            {saving ? "Menyimpan" : "Simpan"}
          </button>
        </div>
      </form>
    </Sheet>
  );
}
