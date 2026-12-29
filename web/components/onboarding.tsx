"use client";

import { type FormEvent, useState } from "react";
import { messageOf } from "@/lib/api";
import { saveSettings } from "@/lib/data";
import { DEFAULT_WEEK, toWindows, weekProblem } from "@/lib/hours";
import type { Settings } from "@/lib/types";
import mark from "@/public/logo/schenary-mark.webp";
import { DayChips } from "./day-chips";
import { HoursEditor } from "./hours-editor";
import { LimitSlider } from "./limit-slider";
import { Logo } from "./logo";

const STEPS = ["Hari aktif", "Jam aktif", "Batas harian"];

export function Onboarding({ quiet, voice }: Pick<Settings, "quiet" | "voice">) {
  const [step, setStep] = useState(0);
  const [week, setWeek] = useState(DEFAULT_WEEK);
  const [minutes, setMinutes] = useState(300);
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const last = step === STEPS.length - 1;

  async function onSubmit(event: FormEvent) {
    event.preventDefault();
    const problem = step === 0 ? weekProblem({ ...week, ranges: DEFAULT_WEEK.ranges }) : weekProblem(week);
    setError(problem);
    if (problem) return;
    if (!last) {
      setStep(step + 1);
      return;
    }
    setSaving(true);
    try {
      await saveSettings({ max_daily_min: minutes, work_hours: toWindows(week), busy_times: [], quiet, voice });
    } catch (cause) {
      setError(messageOf(cause));
      setSaving(false);
    }
  }

  return (
    <main className="mx-auto flex min-h-dvh w-full max-w-[480px] flex-col px-5 pt-[max(20px,env(safe-area-inset-top))] pb-[max(20px,env(safe-area-inset-bottom))] sm:justify-center">
      <div className="mb-10 flex items-center justify-between">
        <Logo image={mark} alt="Schenary" className="h-auto w-7" />
        <p className="tabular text-[13px] text-ink-2">
          {step + 1} dari {STEPS.length}
        </p>
      </div>
      <form
        onSubmit={onSubmit}
        onClick={() => setError(null)}
        onChange={() => setError(null)}
        className="flex flex-1 flex-col sm:flex-none"
      >
        <h1 className="mb-6 text-[28px] leading-tight font-semibold tracking-[-0.02em]" aria-live="polite">
          {STEPS[step]}
        </h1>
        <div className="flex-1 sm:min-h-64">
          {step === 0 && (
            <DayChips
              legend="Hari apa saja kamu beraktivitas?"
              days={week.days}
              onChange={(days) => setWeek({ ...week, days })}
            />
          )}
          {step === 1 && <HoursEditor week={week} onChange={setWeek} />}
          {step === 2 && <LimitSlider minutes={minutes} onChange={setMinutes} />}
          {error && (
            <p role="alert" className="mt-4 text-danger">
              {error}
            </p>
          )}
        </div>
        <div className="mt-8 flex gap-3">
          {step > 0 && (
            <button type="button" className="secondary px-6" disabled={saving} onClick={() => setStep(step - 1)}>
              Kembali
            </button>
          )}
          <button type="submit" className="primary flex-1 px-6" disabled={saving}>
            {saving ? "Menyimpan" : last ? "Simpan" : "Lanjut"}
          </button>
        </div>
      </form>
    </main>
  );
}
