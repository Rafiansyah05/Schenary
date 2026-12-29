"use client";

import { type FormEvent, useState } from "react";
import { messageOf } from "@/lib/api";
import { deleteRoutine, deleteTask, keepOne, repeatTask, routinesData, saveRoutine, saveTask } from "@/lib/data";
import { type TaskKind, kindOf } from "@/lib/kind";
import { useResource } from "@/lib/resource";
import { dayName, dayOf, fromInput, isPast, toInput, today, weekdayOf } from "@/lib/time";
import type { Task, TaskPatch } from "@/lib/types";
import { ChoiceChips } from "./choice-chips";
import { Failure } from "./feedback";
import { type RepeatDraft, RepeatFields, draftOf, repeatInput, repeatProblem } from "./repeat-fields";

const KINDS = [
  { value: "task", label: "Tugas" },
  { value: "fixed", label: "Jadwal tetap" },
  { value: "routine", label: "Rutinitas" },
] as const;

const PRIORITIES = [
  { value: 1, label: "Penting" },
  { value: 2, label: "Biasa" },
  { value: 3, label: "Santai" },
] as const;

const HINTS: Record<TaskKind, string> = {
  task: "Dicarikan waktu sebelum deadline.",
  fixed: "Berlangsung di tanggal itu, bukan deadline.",
  routine: "Berulang terus sampai kamu hentikan.",
};

const LABEL = "flex min-w-0 flex-col gap-1.5 text-[13px] text-ink-2";

type Scope = "once" | "all";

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

function startingPoint(task: Task, kind: TaskKind) {
  const pinned = toInput(task.fixed_start);
  const planned = pinned || toInput(task.scheduled_at);
  const [plannedDay = "", plannedTime = ""] = planned.split("T");
  const due = kind === "task" ? toInput(task.due_at) : "";
  const day =
    (kind === "fixed" && (pinned.slice(0, 10) || task.starts_on)) || due.slice(0, 10) || plannedDay || today();
  return {
    day,
    time: pinned.startsWith(day) ? pinned.slice(11) : "",
    planned: kind === "fixed" ? "" : planned,
    plannedTime,
    due: kind === "fixed" ? `${day}T23:59` : due,
    first: kind === "task" ? (task.starts_on ?? "") : "",
  };
}

type Props = { task: Task; onClose: () => void };

export function TaskForm({ task, onClose }: Props) {
  const original = kindOf(task);
  const [from] = useState(() => startingPoint(task, original));
  const [kind, setKind] = useState<TaskKind>(original);
  const [scope, setScope] = useState<Scope>("once");
  const [priority, setPriority] = useState(task.priority);
  const [draft, setDraft] = useState<RepeatDraft | null>(null);
  const [saving, setSaving] = useState(false);
  const [confirming, setConfirming] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const { data: routines, error: missing } = useResource(routinesData);

  const occurrence = original === "routine";
  const changed = kind !== original;
  const single = occurrence && !changed && scope === "once";
  const whole = occurrence && !changed && scope === "all";
  const routine = routines?.find(({ id }) => id === task.routine_id);
  const repeat =
    draft ?? (occurrence && !changed ? draftOf(routine) : { ...draftOf(undefined, from.day), days: [weekdayOf(from.day)] });
  const loading = occurrence && !changed && !routine;

  function reset() {
    setError(null);
    setConfirming(false);
  }

  function choose(next: TaskKind) {
    setKind(next);
    limit("once");
  }

  function limit(next: Scope) {
    setScope(next);
    setDraft(null);
    reset();
  }

  function repeatAs(next: RepeatDraft) {
    setDraft(next);
    setScope("all");
    reset();
  }

  function plan(form: FormData, minutes: number): { patch: TaskPatch; problem: string | null } {
    const text = (name: string) => String(form.get(name) ?? "");
    if (kind === "fixed") {
      const day = text("day");
      const time = text("time");
      if (!changed && day === from.day && time === from.time) return { patch: {}, problem: null };
      const fixed_start = time ? fromInput(`${day}T${time}`) : null;
      const gone = !time && day < today() ? "Tanggalnya sudah lewat." : null;
      return {
        patch: { fixed_start, starts_on: day, due_at: null },
        problem: gone ?? scheduleProblem(fixed_start, null, minutes),
      };
    }
    const moved = changed || text("start") !== from.planned;
    const start = fromInput(text("start"));
    const due_at = single ? null : fromInput(text("due"));
    const starts_on = text("first") || null;
    const delayed = !single && (changed || starts_on !== (task.starts_on ?? null));
    return {
      patch: { ...(!single && { due_at }), ...(moved && { fixed_start: start }), ...(delayed && { starts_on }) },
      problem:
        (moved ? scheduleProblem(start, due_at, minutes) : null) ??
        firstDayProblem(starts_on, delayed ? (moved ? start : task.fixed_start) : null, due_at),
    };
  }

  async function onSubmit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    const form = new FormData(event.currentTarget);
    const shared = { title: String(form.get("title")).trim(), duration_min: Number(form.get("duration")), priority };
    const repeating = kind === "routine" && !single;
    const { patch, problem } = repeating
      ? { patch: {}, problem: repeatProblem(repeat) }
      : plan(form, shared.duration_min);
    setError(problem);
    if (problem) return;
    setSaving(true);
    try {
      if (repeating) {
        const input = { ...shared, ...repeatInput(repeat), start_time: String(form.get("clock")) };
        await (task.routine_id ? saveRoutine(task.routine_id, input) : repeatTask(task.id, input));
      } else {
        await (occurrence && changed ? keepOne : saveTask)(task.id, { ...shared, ...patch });
      }
      onClose();
    } catch (cause) {
      setError(messageOf(cause));
      setSaving(false);
    }
  }

  async function onDelete() {
    if (!confirming) {
      setConfirming(true);
      return;
    }
    if (!whole || !task.routine_id) {
      void deleteTask(task.id);
      onClose();
      return;
    }
    setSaving(true);
    try {
      await deleteRoutine(task.routine_id);
      onClose();
    } catch (cause) {
      setError(messageOf(cause));
      setSaving(false);
    }
  }

  const removal = whole
    ? { ask: "Hentikan", sure: "Yakin hentikan?" }
    : occurrence
      ? { ask: "Lewati sekali", sure: "Yakin lewati?" }
      : { ask: "Hapus", sure: "Yakin hapus?" };

  return (
    <form onSubmit={onSubmit} className="flex min-h-0 grow flex-col">
      <div className="flex min-h-0 grow flex-col gap-4 overflow-y-auto px-5 pt-3 pb-1">
        <label className={LABEL}>
          Judul
          <input name="title" className="field" defaultValue={task.title} maxLength={200} required />
        </label>
        <ChoiceChips
          legend="Jenis"
          name="kind"
          options={KINDS}
          value={kind}
          onChange={choose}
          hint={HINTS[kind]}
        />
        {occurrence && changed && (
          <p>Rutinitasnya dihentikan. Yang tersisa hanya jadwal {dayName(from.day)} ini.</p>
        )}
        {loading && missing && <Failure message={missing} onRetry={routinesData.refresh} />}
        {loading && !missing && <p className="text-ink-2">Memuat rutinitas</p>}
        {kind === "routine" && !loading && <RepeatFields draft={repeat} onChange={repeatAs} />}
        {occurrence && !changed && (
          <ChoiceChips
            legend="Ubah untuk"
            name="scope"
            options={[
              { value: "once", label: `${dayName(from.day)} saja` },
              { value: "all", label: "Semua hari" },
            ]}
            value={scope}
            onChange={limit}
          />
        )}
        {kind === "routine" && !single && !loading && (
          <label className={LABEL}>
            Jam mulai
            <input
              name="clock"
              type="time"
              className="field tabular"
              defaultValue={whole ? routine?.start_time.slice(0, 5) : from.plannedTime}
              required
            />
          </label>
        )}
        {kind === "fixed" && (
          <div className="grid grid-cols-1 gap-4 min-[360px]:grid-cols-2">
            <label className={LABEL}>
              Tanggal
              <input name="day" type="date" className="field tabular" defaultValue={from.day} required />
            </label>
            <label className={LABEL}>
              Jam (opsional)
              <input
                name="time"
                type="time"
                className="field tabular"
                defaultValue={occurrence ? from.plannedTime : from.time}
              />
            </label>
          </div>
        )}
        {(kind === "task" || single) && (
          <div className="grid grid-cols-1 gap-4 min-[480px]:grid-cols-2">
            <label className={LABEL}>
              {single ? "Jadwal mulai" : "Jadwal mulai (opsional)"}
              <input
                key={kind}
                name="start"
                type="datetime-local"
                className="field tabular"
                defaultValue={changed ? "" : from.planned}
              />
            </label>
            {kind === "task" && (
              <label className={LABEL}>
                Deadline (opsional)
                <input name="due" type="datetime-local" className="field tabular" defaultValue={from.due} />
              </label>
            )}
          </div>
        )}
        {kind === "task" && (
          <label className={LABEL}>
            Baru dimulai tanggal (opsional)
            <input name="first" type="date" className="field tabular" defaultValue={from.first} />
          </label>
        )}
        <label className={LABEL}>
          Durasi (menit)
          <input
            name="duration"
            type="number"
            inputMode="numeric"
            min={1}
            max={kind === "routine" ? 720 : 6000}
            className="field tabular"
            defaultValue={task.duration_min}
            required
          />
        </label>
        <ChoiceChips
          legend="Prioritas"
          name="priority"
          options={PRIORITIES}
          value={priority}
          onChange={setPriority}
        />
      </div>
      <div className="shrink-0 px-5 pt-3 pb-[max(20px,env(safe-area-inset-bottom))]">
        {error && (
          <p role="alert" className="mb-3 text-danger">
            {error}
          </p>
        )}
        <div className="flex items-center justify-between gap-3">
          <button
            type="button"
            className="quiet -ml-3 text-danger hover:text-danger"
            disabled={saving}
            onClick={() => void onDelete()}
          >
            {confirming ? removal.sure : removal.ask}
          </button>
          <button type="submit" className="primary px-6" disabled={saving || (whole && loading)}>
            {saving ? "Menyimpan" : "Simpan"}
          </button>
        </div>
      </div>
    </form>
  );
}
