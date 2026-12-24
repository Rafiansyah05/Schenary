"use client";

import { arrangeTask, todayData, usageData } from "@/lib/data";
import { useResource } from "@/lib/resource";
import { dayOf, longDay, moment, timeOf, timeRange, today } from "@/lib/time";
import type { Block } from "@/lib/types";
import { BalanceWarning } from "./balance-warning";
import { BlockActions } from "./block-actions";
import { Failure, Skeleton } from "./feedback";
import { LateIcon } from "./icons";
import { useOverlays } from "./overlays";
import { Screen, Section } from "./screen";
import { StuckCard } from "./stuck-card";

const EVERY_MINUTE = 60_000;

export function TodayScreen() {
  const { data, error } = useResource(todayData, EVERY_MINUTE);
  const usage = useResource(usageData);
  const { editTask } = useOverlays();
  const empty = data && !data.current && [data.late, data.next, data.stuck].every((list) => list.length === 0);

  return (
    <Screen title={longDay(today())} composer>
      {error && <Failure message={error} onRetry={todayData.refresh} />}
      <BalanceWarning usage={usage.data} />
      {!data && !error && <Skeleton label="Memuat jadwal" />}
      {empty && <p className="py-10 text-ink-2">Belum ada jadwal.</p>}
      {data?.current && (
        <Section title={data.current.status === "in_progress" ? "Sedang dikerjakan" : "Sekarang"}>
          <article className="rounded-card border border-line bg-surface p-5">
            <h3 className="text-xl font-medium break-words">{data.current.title}</h3>
            <p className="tabular mt-1 mb-5 text-ink-2">
              {timeRange(data.current.starts_at, data.current.ends_at)}
            </p>
            <BlockActions key={data.current.id} block={data.current} />
          </article>
        </Section>
      )}
      {data && data.late.length > 0 && (
        <Section title="Terlewat">
          <Rows blocks={data.late} late />
        </Section>
      )}
      {data && data.stuck.length > 0 && (
        <Section title="Belum dapat jadwal">
          <div className="flex flex-col gap-3">
            {data.stuck.map((stuck) => (
              <StuckCard
                key={stuck.task.id}
                stuck={stuck}
                onArrange={(choice) => arrangeTask(stuck.task.id, choice)}
                onEdit={editTask}
              />
            ))}
          </div>
        </Section>
      )}
      {data && data.next.length > 0 && (
        <Section title="Berikutnya">
          <Rows blocks={data.next} />
        </Section>
      )}
    </Screen>
  );
}

function Rows({ blocks, late = false }: { blocks: Block[]; late?: boolean }) {
  const { openBlock } = useOverlays();

  return (
    <ul className="-mx-3">
      {blocks.map((block) => (
        <li key={block.id}>
          <button
            type="button"
            className="flex min-h-12 w-full items-baseline gap-4 rounded-xl px-3 py-2.5 text-left hover:bg-surface active:opacity-70"
            onClick={() => openBlock(block)}
          >
            <span className={`tabular shrink-0 ${late ? "flex items-center gap-1 text-warning" : "text-ink-2"}`}>
              {late && <LateIcon />}
              {dayOf(block.starts_at) === today() ? timeOf(block.starts_at) : moment(block.starts_at)}
            </span>
            <span className="min-w-0 text-base font-medium break-words">{block.title}</span>
          </button>
        </li>
      ))}
    </ul>
  );
}
