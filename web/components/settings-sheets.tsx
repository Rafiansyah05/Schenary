"use client";

import { type ComponentProps, type ReactNode, useEffect, useState } from "react";
import { messageOf } from "@/lib/api";
import { type BusyGroup, rangeProblem, toRange, toWeek, toWindows, weekProblem } from "@/lib/hours";
import { percent } from "@/lib/time";
import type { Quiet, Voice, WorkWindow } from "@/lib/types";
import { speak, stopSpeaking, unlockVoice } from "@/lib/voice";
import { Check } from "./check";
import { DayChips } from "./day-chips";
import { HoursEditor, RangeFields } from "./hours-editor";
import { LimitSlider } from "./limit-slider";
import { Sheet } from "./sheet";
import { Slider } from "./slider";

const SAMPLE = "Laporan dijadwalkan besok pukul tiga sore.";
const NEW_BUSY: BusyGroup = { label: "", days: [], start: "08:00", end: "10:00" };

type FormProps = {
  title: string;
  check?: () => string | null;
  save: () => Promise<void>;
  remove?: () => Promise<void>;
  onClose: () => void;
  children: ReactNode;
};

function SheetForm({ title, check, save, remove, onClose, children }: FormProps) {
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<string | null>(null);

  async function run(action: () => Promise<void>) {
    setSaving(true);
    setError(null);
    try {
      await action();
      onClose();
    } catch (cause) {
      setError(messageOf(cause));
      setSaving(false);
    }
  }

  return (
    <Sheet title={title} onClose={onClose}>
      <form
        className="flex flex-col gap-5 overflow-y-auto px-5 pt-3 pb-[max(20px,env(safe-area-inset-bottom))]"
        onClick={() => setError(null)}
        onChange={() => setError(null)}
        onSubmit={(event) => {
          event.preventDefault();
          const problem = check?.() ?? null;
          setError(problem);
          if (!problem) void run(save);
        }}
      >
        {children}
        {error && (
          <p role="alert" className="text-danger">
            {error}
          </p>
        )}
        <div className="flex items-center justify-end gap-3">
          {remove && (
            <button
              type="button"
              className="quiet mr-auto -ml-3 text-danger hover:text-danger"
              disabled={saving}
              onClick={() => void run(remove)}
            >
              Hapus
            </button>
          )}
          <button type="submit" className="primary px-6" disabled={saving}>
            {saving ? "Menyimpan" : "Simpan"}
          </button>
        </div>
      </form>
    </Sheet>
  );
}

type HoursProps = {
  windows: WorkWindow[];
  onSave: (windows: WorkWindow[]) => Promise<void>;
  onClose: () => void;
};

export function HoursSheet({ windows, onSave, onClose }: HoursProps) {
  const [week, setWeek] = useState(() => toWeek(windows));

  return (
    <SheetForm
      title="Jam kerja"
      check={() => weekProblem(week)}
      save={() => onSave(toWindows(week))}
      onClose={onClose}
    >
      <DayChips legend="Hari" days={week.days} onChange={(days) => setWeek({ ...week, days })} />
      {week.days.length > 0 && <HoursEditor week={week} onChange={setWeek} />}
    </SheetForm>
  );
}

type LimitProps = { minutes: number; onSave: (minutes: number) => Promise<void>; onClose: () => void };

export function LimitSheet({ minutes: initial, onSave, onClose }: LimitProps) {
  const [minutes, setMinutes] = useState(initial);

  return (
    <SheetForm title="Batas harian" save={() => onSave(minutes)} onClose={onClose}>
      <LimitSlider minutes={minutes} onChange={setMinutes} />
    </SheetForm>
  );
}

type QuietProps = { quiet: Quiet; onSave: (quiet: Quiet) => Promise<void>; onClose: () => void };

export function QuietSheet({ quiet: initial, onSave, onClose }: QuietProps) {
  const [quiet, setQuiet] = useState({ ...initial, ...toRange(initial) });

  function check() {
    if (!quiet.start || !quiet.end) return "Isi jam mulai dan jam selesai.";
    return quiet.enabled && quiet.start === quiet.end ? "Jam mulai dan selesai tidak boleh sama." : null;
  }

  return (
    <SheetForm title="Jam tenang" check={check} save={() => onSave(quiet)} onClose={onClose}>
      <Check checked={quiet.enabled} onChange={() => setQuiet({ ...quiet, enabled: !quiet.enabled })}>
        Tahan notifikasi
      </Check>
      {quiet.enabled && (
        <RangeFields name="jam tenang" range={quiet} onChange={(range) => setQuiet({ ...quiet, ...range })} />
      )}
    </SheetForm>
  );
}

type VoiceProps = { voice: Voice; onSave: (voice: Voice) => Promise<void>; onClose: () => void };

export function VoiceSheet({ voice: initial, onSave, onClose }: VoiceProps) {
  const [voice, setVoice] = useState(initial);

  useEffect(() => stopSpeaking, []);

  return (
    <SheetForm title="Suara balasan" save={() => onSave(voice)} onClose={onClose}>
      <VoiceSlider
        label="Kecepatan"
        value={voice.rate}
        max={100}
        ends={["Lambat", "Cepat"]}
        onChange={(rate) => setVoice({ ...voice, rate })}
      />
      <VoiceSlider
        label="Nada"
        value={voice.pitch}
        max={50}
        ends={["Rendah", "Tinggi"]}
        onChange={(pitch) => setVoice({ ...voice, pitch })}
      />
      <button
        type="button"
        className="secondary self-start px-5"
        onClick={() => {
          unlockVoice();
          void speak(SAMPLE, voice);
        }}
      >
        Coba suara
      </button>
    </SheetForm>
  );
}

type VoiceSliderProps = Pick<ComponentProps<typeof Slider>, "label" | "value" | "max" | "ends" | "onChange">;

function VoiceSlider(props: VoiceSliderProps) {
  return (
    <div>
      <p className="flex items-baseline justify-between">
        <span className="text-[13px] text-ink-2">{props.label}</span>
        <output className="tabular text-base font-medium">{percent(props.value)}</output>
      </p>
      <Slider {...props} shown={percent(props.value)} min={-50} step={5} />
    </div>
  );
}

type BusyProps = {
  group?: BusyGroup;
  onSave: (group: BusyGroup | null) => Promise<void>;
  onClose: () => void;
};

export function BusySheet({ group: initial, onSave, onClose }: BusyProps) {
  const [group, setGroup] = useState(initial ?? NEW_BUSY);

  function check() {
    if (!group.label.trim()) return "Isi namanya dulu.";
    if (group.days.length === 0) return "Pilih minimal satu hari.";
    return rangeProblem([group]);
  }

  return (
    <SheetForm
      title="Jam sibuk"
      check={check}
      save={() => onSave({ ...group, label: group.label.trim() })}
      remove={initial && (() => onSave(null))}
      onClose={onClose}
    >
      <label className="flex flex-col gap-1.5 text-[13px] text-ink-2">
        Nama
        <input
          className="field placeholder:text-ink-2"
          value={group.label}
          maxLength={60}
          placeholder="Misalnya kuliah"
          onChange={(event) => setGroup({ ...group, label: event.target.value })}
        />
      </label>
      <DayChips legend="Hari" days={group.days} onChange={(days) => setGroup({ ...group, days })} />
      <RangeFields name="jam sibuk" range={group} onChange={(range) => setGroup({ ...group, ...range })} />
    </SheetForm>
  );
}
