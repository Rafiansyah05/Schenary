"use client";

import { useState } from "react";
import { weekData } from "@/lib/data";
import { WEEKDAYS } from "@/lib/hours";
import { useResource } from "@/lib/resource";
import { addDays, dayOf, longDay, mondayOf, timeOf, timeRange, today, weekRange } from "@/lib/time";
import type { Block } from "@/lib/types";
import { Failure, Skeleton } from "./feedback";
import { BackIcon, DoneIcon, LateIcon } from "./icons";
import { useOverlays } from "./overlays";
import { Screen } from "./screen";

const PIXELS_PER_MINUTE = 0.8;
const SHORTEST = 64;
const LONGEST = 240;

export function ScheduleScreen() {
  const [day, setDay] = useState(today);
  const monday = mondayOf(day);
  const week = weekData(monday);
  const { data, error } = useResource(week);
  const blocks = data?.filter((block) => dayOf(block.starts_at) === day);

  return (
    <Screen title="Jadwal">
      <div className="mb-2 flex items-center justify-between">
        <button
          type="button"
          className="quiet -ml-3"
          aria-label="Minggu sebelumnya"
          onClick={() => setDay(addDays(day, -7))}
        >
          <BackIcon />
        </button>
        <p className="tabular text-ink-2" aria-live="polite">
          {weekRange(monday)}
        </p>
        <button
          type="button"
          className="quiet -mr-3 rotate-180"
          aria-label="Minggu berikutnya"
          onClick={() => setDay(addDays(day, 7))}
        >
          <BackIcon />
        </button>
      </div>

      <div role="group" aria-label="Pilih hari" className="-mx-4 mb-6 grid grid-cols-7 sm:mx-0">
        {WEEKDAYS.map(({ value, short }) => {
          const date = addDays(monday, value - 1);
          const filled = data?.some((block) => dayOf(block.starts_at) === date);
          return (
            <button
              key={date}
              type="button"
              aria-pressed={date === day}
              aria-label={`${longDay(date)}${filled ? ", ada jadwal" : ""}`}
              onClick={() => setDay(date)}
              className="flex h-[72px] flex-col items-center justify-center gap-0.5 rounded-xl text-ink-2 hover:text-ink active:opacity-70 aria-pressed:bg-surface-2 aria-pressed:text-ink"
            >
              <span className="text-[13px]">{short}</span>
              <span
                className={`tabular text-base font-medium ${date === today() ? "text-green-light" : ""}`}
              >
                {Number(date.slice(8))}
              </span>
              <span className={`h-1 w-4 rounded-[1px] ${filled ? "bg-ink-3" : ""}`} />
            </button>
          );
        })}
      </div>

      {error && <Failure message={error} onRetry={week.refresh} />}
      {!data && !error && <Skeleton label="Memuat jadwal" />}
      {blocks?.length === 0 && <p className="py-6 text-ink-2">Belum ada jadwal.</p>}
      {blocks && blocks.length > 0 && (
        <ol className="flex flex-col gap-2.5">
          {blocks.map((block) => (
            <li key={block.id} className="flex gap-4">
              <span className="tabular w-11 shrink-0 pt-3.5 text-[13px] text-ink-2">
                {timeOf(block.starts_at)}
              </span>
              <TimelineBlock block={block} />
            </li>
          ))}
        </ol>
      )}
    </Screen>
  );
}

function TimelineBlock({ block }: { block: Block }) {
  const { openBlock } = useOverlays();
  const minutes = (Date.parse(block.ends_at) - Date.parse(block.starts_at)) / 60_000;
  const minHeight = Math.min(LONGEST, Math.max(SHORTEST, minutes * PIXELS_PER_MINUTE));
  const missed = block.late || block.status === "missed";
  const shape = "min-w-0 flex-1 rounded-card border bg-surface px-4 py-3 text-left";
  const content = (
    <>
      <span className="block text-base font-medium break-words">{block.title}</span>
      <span className="tabular flex flex-wrap items-center gap-x-3 text-[13px]">
        <span className="text-ink-2">{timeRange(block.starts_at, block.ends_at)}</span>
        {missed && (
          <span className="flex items-center gap-1 text-warning">
            <LateIcon />
            Terlewat
          </span>
        )}
        {block.status === "in_progress" && <span className="text-green-light">Sedang dikerjakan</span>}
        {block.status === "done" && (
          <span className="flex items-center gap-1 text-green">
            <DoneIcon />
            Selesai
          </span>
        )}
      </span>
    </>
  );

  if (block.status === "done" || block.status === "missed") {
    return (
      <div className={`${shape} ${missed ? "border-warning" : "border-line text-ink-3"}`} style={{ minHeight }}>
        {content}
      </div>
    );
  }
  const edge = missed ? "border-warning" : block.status === "in_progress" ? "border-green" : "border-line";
  return (
    <button
      type="button"
      className={`${shape} ${edge} flex flex-col hover:bg-surface-2 active:opacity-80`}
      style={{ minHeight }}
      onClick={() => openBlock(block)}
    >
      {content}
    </button>
  );
}
