"use client";

import { signOut } from "@/lib/auth";
import { disablePush, onWindows } from "@/lib/device";
import { settingsData, usageData } from "@/lib/data";
import { useResource } from "@/lib/resource";
import { dollars, short } from "@/lib/time";
import type { Usage } from "@/lib/types";
import { BalanceWarning } from "./balance-warning";
import { Failure } from "./feedback";
import { InstallButton, PushToggle } from "./notification-settings";
import { Screen, Section } from "./screen";
import { SettingsSections } from "./settings-sections";

async function leave() {
  await disablePush().catch(() => {});
  await signOut();
}

export function SettingsScreen() {
  const { data, error } = useResource(settingsData);
  const usage = useResource(usageData);
  if (!data) return null;

  return (
    <Screen title="Atur">
      {error && <Failure message={error} onRetry={settingsData.refresh} />}
      <SettingsSections settings={data} />
      <Section title="Notifikasi">
        <PushToggle />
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
