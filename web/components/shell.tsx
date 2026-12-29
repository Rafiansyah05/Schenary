"use client";

import dynamic from "next/dynamic";
import Link from "next/link";
import { usePathname } from "next/navigation";
import { type ReactNode, useEffect } from "react";
import { settingsData } from "@/lib/data";
import { startWorker } from "@/lib/device";
import { listenForChanges } from "@/lib/events";
import { useNotice } from "@/lib/notice";
import { refreshVisible, useResource } from "@/lib/resource";
import { useDeviceZone } from "@/lib/zone";
import logo from "@/public/logo/schenary.webp";
import { Failure } from "./feedback";
import { LateIcon, ScheduleIcon, SettingsIcon, TasksIcon, TodayIcon } from "./icons";
import { Logo } from "./logo";
import { Overlays } from "./overlays";

const Onboarding = dynamic(() => import("./onboarding").then((module) => module.Onboarding));

const TABS = [
  { href: "/", label: "Hari Ini", Icon: TodayIcon },
  { href: "/jadwal", label: "Jadwal", Icon: ScheduleIcon },
  { href: "/tugas", label: "Tugas", Icon: TasksIcon },
  { href: "/atur", label: "Atur", Icon: SettingsIcon },
];

export function Shell({ children }: { children: ReactNode }) {
  const settings = useResource(settingsData);
  useDeviceZone();

  useEffect(() => {
    startWorker().catch(() => {});
    return listenForChanges({ onChange: () => void refreshVisible() });
  }, []);

  if (!settings.data) {
    return (
      <main className="mx-auto max-w-[640px] px-5 py-10">
        {settings.error ? (
          <Failure message={settings.error} onRetry={settingsData.refresh} />
        ) : (
          <p role="status" className="waiting text-ink-2">
            Memuat
          </p>
        )}
      </main>
    );
  }
  if (!settings.data.onboarded) return <Onboarding quiet={settings.data.quiet} voice={settings.data.voice} />;

  return (
    <Overlays>
      <div className="lg:grid lg:grid-cols-[232px_1fr]">
        <Tabs />
        <div className="mx-auto flex min-h-dvh w-full max-w-[640px] flex-col px-5 pb-(--tabs)">{children}</div>
      </div>
      <Notice />
    </Overlays>
  );
}

function Tabs() {
  const path = usePathname();

  return (
    <nav
      aria-label="Menu"
      className="fixed inset-x-0 bottom-0 z-10 border-t border-line bg-bg pb-[env(safe-area-inset-bottom)] lg:sticky lg:top-0 lg:h-dvh lg:border-t-0 lg:border-r lg:px-4 lg:pt-7"
    >
      <Logo image={logo} alt="Schenary" className="mb-9 ml-3 hidden h-auto w-[136px] lg:block" />
      <ul className="mx-auto grid max-w-[640px] grid-cols-4 lg:grid-cols-1 lg:gap-1">
        {TABS.map(({ href, label, Icon }) => (
          <li key={href}>
            <Link
              href={href}
              aria-current={path === href ? "page" : undefined}
              className="flex h-16 flex-col items-center justify-center gap-1 rounded-xl text-[13px] text-ink-2 -outline-offset-2 hover:text-ink active:opacity-70 aria-[current=page]:font-medium aria-[current=page]:text-green-light lg:h-12 lg:flex-row lg:justify-start lg:gap-3 lg:px-3 lg:text-[15px] lg:aria-[current=page]:bg-surface-2"
            >
              <Icon />
              {label}
            </Link>
          </li>
        ))}
      </ul>
    </nav>
  );
}

function Notice() {
  const notice = useNotice();

  return (
    <div
      role="status"
      className="pointer-events-none fixed inset-x-5 bottom-[calc(var(--tabs)+92px)] z-20 flex justify-center lg:left-[252px]"
    >
      {notice && (
        <p
          className={`notice flex max-w-[480px] items-center gap-2 rounded-card border bg-surface-2 px-4 py-3 ${
            notice.failed ? "border-danger text-danger" : "border-field"
          }`}
        >
          {notice.failed && <LateIcon />}
          {notice.text}
        </p>
      )}
    </div>
  );
}
