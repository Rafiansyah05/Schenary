"use client";

import { arrangeTask, blocksOn, weekData } from "@/lib/data";
import { useResource } from "@/lib/resource";
import { mondayOf, timeRange } from "@/lib/time";
import type { Block, Stuck, Task } from "@/lib/types";
import { BlockState } from "./block-state";
import { Failure, NoSchedule } from "./feedback";
import { StuckCard } from "./stuck-card";

const ROW = "flex min-h-11 w-full items-baseline gap-3 rounded-xl px-1.5 py-2.5 text-left";

export const EDIT_HINT = "text-ink underline decoration-field underline-offset-4";

type AgendaProps = {
  day: string;
  stuck: Stuck[];
  selected?: string;
  onSelect: (block: Block) => void;
  onOpen: (block: Block) => void;
  onEdit: (task: Task) => void;
  onHours: () => void;
};

export function Agenda({ day, stuck, selected, onSelect, onOpen, onEdit, onHours }: AgendaProps) {
  const week = weekData(mondayOf(day));
  const { data, error } = useResource(week);
  const blocks = data && blocksOn(data, day);

  return (
    <div className="min-h-0 grow overflow-y-auto" aria-live="polite">
      {error && <Failure message={error} onRetry={week.refresh} />}
      {!data && !error && <p className="px-1.5 py-2 text-ink-2">Memuat jadwal</p>}
      {blocks?.length === 0 && stuck.length === 0 && (
        <div className="px-1.5 py-2">
          <NoSchedule day={day} />
        </div>
      )}
      {stuck.map((one) => (
        <StuckCard
          key={one.task.id}
          stuck={one}
          onHours={onHours}
          onArrange={(choice) => arrangeTask(one.task.id, choice)}
          onEdit={onEdit}
        />
      ))}
      {blocks && blocks.length > 0 && (
        <ol>
          {blocks.map((block) => (
            <li key={block.id}>
              {block.status === "done" ? (
                <div className={`${ROW} text-ink-3`}>
                  <Entry block={block} />
                </div>
              ) : (
                <button
                  type="button"
                  className={`${ROW} -outline-offset-2 hover:bg-surface active:opacity-70 aria-pressed:bg-surface-2`}
                  aria-pressed={block.id === selected}
                  onClick={() => (block.id === selected ? onOpen(block) : onSelect(block))}
                >
                  <Entry block={block} />
                  {block.id === selected && <span className={`${EDIT_HINT} ml-auto shrink-0 text-[13px]`}>Ubah</span>}
                </button>
              )}
            </li>
          ))}
        </ol>
      )}
    </div>
  );
}

function Entry({ block }: { block: Block }) {
  return (
    <>
      <span className="tabular w-24 shrink-0 text-[13px] text-ink-2">{timeRange(block.starts_at, block.ends_at)}</span>
      <span className="min-w-0">
        <span className="block font-medium break-words">{block.title}</span>
        <span className="block text-[13px]">
          <BlockState block={block} />
        </span>
      </span>
    </>
  );
}
