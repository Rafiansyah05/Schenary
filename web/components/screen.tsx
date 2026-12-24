"use client";

import type { ReactNode } from "react";
import mark from "@/public/logo/schenary-mark.webp";
import { Composer } from "./composer";
import { Logo } from "./logo";
import { useOverlays } from "./overlays";

type Props = { title: string; composer?: boolean; children: ReactNode };

export function Screen({ title, composer = false, children }: Props) {
  const { sendText, sendVoice } = useOverlays();

  return (
    <>
      <header className="flex min-h-11 items-center gap-3 pt-[max(20px,env(safe-area-inset-top))] pb-4 lg:pt-6">
        <Logo image={mark} alt="" className="h-auto w-7 lg:hidden" />
        <h1 className="text-[28px] leading-tight font-semibold tracking-[-0.02em]">{title}</h1>
      </header>
      <main className="flex-1 pb-8">{children}</main>
      {composer && (
        <footer className="sticky bottom-(--tabs) -mx-5 bg-bg px-5 pt-3 pb-4 lg:pb-6">
          <Composer label="Tulis tugas" busy={false} size="large" onSend={sendText} onVoice={sendVoice} />
        </footer>
      )}
    </>
  );
}

export function Section({ title, children }: { title: string; children: ReactNode }) {
  return (
    <section className="mb-7">
      <h2 className="mb-2.5 text-[13px] text-ink-2">{title}</h2>
      {children}
    </section>
  );
}
