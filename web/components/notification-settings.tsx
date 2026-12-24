"use client";

import { useState } from "react";
import { messageOf } from "@/lib/api";
import { disablePush, enablePush, install, pushData, useInstallPrompt } from "@/lib/device";
import { notify } from "@/lib/notice";
import { useResource } from "@/lib/resource";
import { Check } from "./check";

const HINTS = {
  install: "Di Safari, tekan Bagikan lalu Tambahkan ke Layar Utama.",
  blocked: "Diblokir. Izinkan lewat pengaturan browser.",
  unsupported: "Browser ini belum mendukung notifikasi.",
};

export function PushToggle() {
  const { data: state } = useResource(pushData);
  const [busy, setBusy] = useState(false);

  async function toggle() {
    setBusy(true);
    try {
      await (state === "on" ? disablePush() : enablePush());
    } catch (error) {
      notify(messageOf(error), true);
    }
    setBusy(false);
  }

  return (
    <div className="rounded-card border border-line bg-surface px-4 py-2">
      {state === "install" || state === "blocked" || state === "unsupported" ? (
        <p className="py-1.5 text-ink-2">{HINTS[state]}</p>
      ) : (
        <Check checked={state === "on"} disabled={busy || !state} onChange={() => void toggle()}>
          Aktif di perangkat ini
        </Check>
      )}
    </div>
  );
}

export function InstallButton() {
  const prompt = useInstallPrompt();

  return (
    prompt && (
      <button type="button" className="secondary mt-1 px-6" onClick={() => void install()}>
        Pasang aplikasi
      </button>
    )
  );
}
