"use client";

import { blocksOn, weekData } from "@/lib/data";
import { useResource } from "@/lib/resource";
import { mondayOf, timeRange } from "@/lib/time";
import { BlockState } from "./block-state";
import { Failure } from "./feedback";

export function Agenda({ day }: { day: string }) {
  const week = weekData(mondayOf(day));
  const { data, error } = useResource(week);
  const blocks = data && blocksOn(data, day);

  return (
    <div className="min-h-0 grow overflow-y-auto pl-1.5" aria-live="polite">
      {error && <Failure message={error} onRetry={week.refresh} />}
      {!data && !error && <p className="py-2 text-ink-2">Memuat jadwal</p>}
      {blocks?.length === 0 && <p className="py-2 text-ink-2">Belum ada jadwal.</p>}
      {blocks && blocks.length > 0 && (
        <ol>
          {blocks.map((block) => (
            <li key={block.id} className="flex items-baseline gap-3 py-1.5">
              <span className="tabular w-24 shrink-0 text-[13px] text-ink-2">
                {timeRange(block.starts_at, block.ends_at)}
              </span>
              <div className={`min-w-0 ${block.status === "done" ? "text-ink-3" : ""}`}>
                <p className="font-medium break-words">{block.title}</p>
                <div className="text-[13px]">
                  <BlockState block={block} />
                </div>
              </div>
            </li>
          ))}
        </ol>
      )}
    </div>
  );
}
