"use client";

import { useRouter } from "next/navigation";
import { type ReactNode, useState } from "react";
import type { Choice, Stuck, Task } from "@/lib/types";
import { LateIcon } from "./icons";

const LABELS: Record<Choice, string> = {
  place: "Jadwalkan",
  over_limit: "Lewati batas sekali",
  shift: "Geser tugas lain",
  any_time: "Cari waktu lain",
};

type ChoicesProps = {
  stuck: Stuck;
  onArrange: (choice: Choice) => Promise<void>;
  children?: (busy: boolean) => ReactNode;
};

export function StuckChoices({ stuck, onArrange, children }: ChoicesProps) {
  const [busy, setBusy] = useState(false);

  async function choose(choice: Choice) {
    setBusy(true);
    await onArrange(choice);
    setBusy(false);
  }

  return (
    <div className="mt-3 flex flex-wrap gap-2">
      {stuck.choices.map((choice) => (
        <button
          key={choice}
          type="button"
          className="secondary px-4"
          disabled={busy}
          onClick={() => void choose(choice)}
        >
          {LABELS[choice]}
        </button>
      ))}
      {children?.(busy)}
    </div>
  );
}

type Props = {
  stuck: Stuck;
  onArrange: (choice: Choice) => Promise<void>;
  onEdit: (task: Task) => void;
  onLeave?: () => void;
  onHours?: () => void;
};

export function StuckCard({ stuck, onArrange, onEdit, onLeave, onHours }: Props) {
  const router = useRouter();

  function addHours() {
    if (onHours) return onHours();
    onLeave?.();
    router.push("/atur");
  }

  return (
    <article className="rounded-card border border-line bg-surface px-4 py-3.5">
      <h3 className="text-base font-medium break-words">{stuck.task.title}</h3>
      <p className="mt-0.5 flex gap-1.5 text-[13px] text-warning">
        <span className="mt-[3px] shrink-0">
          <LateIcon />
        </span>
        {stuck.message}
      </p>
      <StuckChoices stuck={stuck} onArrange={onArrange}>
        {(busy) => (
          <>
            {stuck.needs_hours && (
              <button type="button" className="secondary px-4" disabled={busy} onClick={addHours}>
                Ubah jam aktif
              </button>
            )}
            <button type="button" className="secondary px-4" disabled={busy} onClick={() => onEdit(stuck.task)}>
              Ubah
            </button>
          </>
        )}
      </StuckChoices>
    </article>
  );
}
