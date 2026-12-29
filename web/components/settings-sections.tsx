"use client";

import dynamic from "next/dynamic";
import { useState } from "react";
import { saveSettings } from "@/lib/data";
import { type BusyGroup, fromBusyGroups, showDays, showRange, summarize, toBusyGroups, toRange } from "@/lib/hours";
import { duration, percent, zoneName } from "@/lib/time";
import type { Settings, SettingsInput } from "@/lib/types";
import { Section } from "./screen";

const HoursSheet = dynamic(() => import("./settings-sheets").then((module) => module.HoursSheet));
const LimitSheet = dynamic(() => import("./settings-sheets").then((module) => module.LimitSheet));
const QuietSheet = dynamic(() => import("./settings-sheets").then((module) => module.QuietSheet));
const VoiceSheet = dynamic(() => import("./settings-sheets").then((module) => module.VoiceSheet));
const BusySheet = dynamic(() => import("./settings-sheets").then((module) => module.BusySheet));

type Open = { kind: "hours" } | { kind: "quiet" } | { kind: "voice" } | { kind: "limit" } | { kind: "busy"; index: number };

const ROW =
  "block w-full rounded-card border border-line bg-surface px-4 py-3.5 text-left hover:bg-surface-2 active:opacity-80";

export function SettingsSections({ settings }: { settings: Settings }) {
  const [open, setOpen] = useState<Open | null>(null);
  const { max_daily_min, work_hours, busy_times, quiet, voice } = settings;
  const busy = toBusyGroups(busy_times);
  const close = () => setOpen(null);
  const save = (change: Partial<SettingsInput>) =>
    saveSettings({ max_daily_min, work_hours, busy_times, quiet, voice, ...change });
  const saveBusy = (index: number, group: BusyGroup | null) => {
    const rest = busy.filter((_, at) => at !== index);
    return save({ busy_times: fromBusyGroups(group ? [...rest, group] : rest) });
  };

  return (
    <>
      <Section title="Jam aktif">
        <button type="button" className={ROW} onClick={() => setOpen({ kind: "hours" })}>
          {summarize(work_hours).map(({ days, hours }) => (
            <span key={hours} className="flex flex-wrap items-baseline gap-x-4">
              <span className="min-w-20 text-base font-medium">{days}</span>
              <span className="tabular text-ink-2">{hours}</span>
            </span>
          ))}
        </button>
        <p className="mt-2 text-[13px] text-ink-2">Mengikuti jam perangkat ini, sekarang {zoneName()}.</p>
      </Section>
      <Section title="Batas harian">
        <button type="button" className={`${ROW} text-base font-medium`} onClick={() => setOpen({ kind: "limit" })}>
          {duration(max_daily_min)}
        </button>
      </Section>
      <Section title="Jam sibuk rutin">
        <ul className="flex flex-col gap-3">
          {busy.map((group, index) => (
            <li key={`${group.label} ${showRange(group)}`}>
              <button type="button" className={ROW} onClick={() => setOpen({ kind: "busy", index })}>
                <span className="block text-base font-medium break-words">{group.label}</span>
                <span className="tabular flex flex-wrap gap-x-3 text-[13px] text-ink-2">
                  <span>{showDays(group.days)}</span>
                  <span>{showRange(group)}</span>
                </span>
              </button>
            </li>
          ))}
        </ul>
        <button
          type="button"
          className="quiet mt-1 -ml-3"
          onClick={() => setOpen({ kind: "busy", index: busy.length })}
        >
          + Jam sibuk
        </button>
      </Section>
      <Section title="Jam tenang">
        <button
          type="button"
          className={`${ROW} tabular text-base font-medium`}
          onClick={() => setOpen({ kind: "quiet" })}
        >
          {quiet.enabled ? showRange(toRange(quiet)) : "Mati"}
        </button>
      </Section>
      <Section title="Suara balasan">
        <button
          type="button"
          className={ROW}
          onClick={() => setOpen({ kind: "voice" })}
        >
          <span className="flex flex-wrap items-baseline gap-x-4">
            <span className="text-base font-medium">Gadis</span>
            <span className="tabular text-[13px] text-ink-2">Kecepatan {percent(voice.rate)}</span>
          </span>
        </button>
      </Section>

      {open?.kind === "hours" && (
        <HoursSheet windows={work_hours} onSave={(windows) => save({ work_hours: windows })} onClose={close} />
      )}
      {open?.kind === "limit" && (
        <LimitSheet minutes={max_daily_min} onSave={(minutes) => save({ max_daily_min: minutes })} onClose={close} />
      )}
      {open?.kind === "quiet" && (
        <QuietSheet quiet={quiet} onSave={(next) => save({ quiet: next })} onClose={close} />
      )}
      {open?.kind === "voice" && (
        <VoiceSheet voice={voice} onSave={(next) => save({ voice: next })} onClose={close} />
      )}
      {open?.kind === "busy" && (
        <BusySheet group={busy[open.index]} onSave={(group) => saveBusy(open.index, group)} onClose={close} />
      )}
    </>
  );
}
