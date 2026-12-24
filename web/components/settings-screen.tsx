"use client";

import dynamic from "next/dynamic";
import { useState } from "react";
import { signOut } from "@/lib/auth";
import { disablePush, onWindows } from "@/lib/device";
import { saveSettings, settingsData, usageData } from "@/lib/data";
import { type BusyGroup, fromBusyGroups, showDays, showRange, summarize, toBusyGroups, toRange } from "@/lib/hours";
import { useResource } from "@/lib/resource";
import { dollars, duration, percent, short } from "@/lib/time";
import type { SettingsInput, Usage } from "@/lib/types";
import { BalanceWarning } from "./balance-warning";
import { Failure } from "./feedback";
import { InstallButton, PushToggle } from "./notification-settings";
import { Screen, Section } from "./screen";

const HoursSheet = dynamic(() => import("./settings-sheets").then((module) => module.HoursSheet));
const LimitSheet = dynamic(() => import("./settings-sheets").then((module) => module.LimitSheet));
const QuietSheet = dynamic(() => import("./settings-sheets").then((module) => module.QuietSheet));
const VoiceSheet = dynamic(() => import("./settings-sheets").then((module) => module.VoiceSheet));
const BusySheet = dynamic(() => import("./settings-sheets").then((module) => module.BusySheet));

type Open = { kind: "hours" } | { kind: "quiet" } | { kind: "voice" } | { kind: "limit" } | { kind: "busy"; index: number };

const ROW =
  "block w-full rounded-card border border-line bg-surface px-4 py-3.5 text-left hover:bg-surface-2 active:opacity-80";

async function leave() {
  await disablePush().catch(() => {});
  await signOut();
}

export function SettingsScreen() {
  const { data, error } = useResource(settingsData);
  const usage = useResource(usageData);
  const [open, setOpen] = useState<Open | null>(null);
  if (!data) return null;

  const { max_daily_min, work_hours, busy_times, quiet, voice } = data;
  const busy = toBusyGroups(busy_times);
  const close = () => setOpen(null);
  const save = (change: Partial<SettingsInput>) =>
    saveSettings({ max_daily_min, work_hours, busy_times, quiet, voice, ...change });
  const saveBusy = (index: number, group: BusyGroup | null) => {
    const rest = busy.filter((_, at) => at !== index);
    return save({ busy_times: fromBusyGroups(group ? [...rest, group] : rest) });
  };

  return (
    <Screen title="Atur">
      {error && <Failure message={error} onRetry={settingsData.refresh} />}
      <Section title="Jam kerja">
        <button type="button" className={ROW} onClick={() => setOpen({ kind: "hours" })}>
          {summarize(work_hours).map(({ days, hours }) => (
            <span key={hours} className="flex flex-wrap items-baseline gap-x-4">
              <span className="min-w-20 text-base font-medium">{days}</span>
              <span className="tabular text-ink-2">{hours}</span>
            </span>
          ))}
        </button>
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
      <Section title="Notifikasi">
        <PushToggle />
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
          className={`${ROW} text-base font-medium`}
          onClick={() => setOpen({ kind: "voice" })}
        >
          Gadis
          <span className="tabular flex gap-x-4 text-[13px] font-normal text-ink-2">
            <span>Kecepatan {percent(voice.rate)}</span>
            <span>Nada {percent(voice.pitch)}</span>
          </span>
        </button>
      </Section>
      <Section title="Pemakaian AI">
        {usage.error && <Failure message={usage.error} onRetry={usageData.refresh} />}
        <BalanceWarning usage={usage.data} />
        {usage.data && <UsageCard usage={usage.data} />}
        {!usage.data && !usage.error && (
          <p role="status" className="waiting text-ink-2">
            Memuat
          </p>
        )}
      </Section>
      {onWindows() && (
        <Section title="Pulau di laptop">
          <a href="/unduh/Schenary.exe" download className="secondary px-6">
            Unduh untuk Windows
          </a>
        </Section>
      )}
      <InstallButton />
      <button type="button" className="quiet mt-4 -ml-3 block" onClick={() => void leave()}>
        Keluar
      </button>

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
    </Screen>
  );
}

function UsageCard({ usage }: { usage: Usage }) {
  return (
    <div className="tabular rounded-card border border-line bg-surface px-4 py-3.5">
      <p className="text-base font-medium">
        {usage.balance_usd === null ? "Saldo belum terbaca" : `Sisa saldo ${dollars(usage.balance_usd)}`}
      </p>
      <p className="flex flex-wrap gap-x-4 text-[13px] text-ink-2">
        <span>Bulan ini {dollars(usage.cost_usd)}</span>
        <span>{short(usage.requests)} permintaan</span>
        <span>{short(usage.tokens)} token</span>
      </p>
    </div>
  );
}
