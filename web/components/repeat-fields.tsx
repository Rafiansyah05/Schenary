import { WEEKDAYS } from "@/lib/hours";
import { today } from "@/lib/time";
import type { Routine } from "@/lib/types";
import { ChoiceChips } from "./choice-chips";
import { DayChips } from "./day-chips";

const REPEATS = [
  { value: "daily", label: "Harian" },
  { value: "weekly", label: "Mingguan" },
  { value: "monthly", label: "Bulanan" },
] as const;

type Repeat = (typeof REPEATS)[number]["value"];

export type RepeatDraft = { repeat: Repeat; days: number[]; date: number };

const EVERY_DAY = WEEKDAYS.map(({ value }) => value);

export function draftOf(routine?: Routine, day = today()): RepeatDraft {
  const date = routine?.month_day ?? Number(day.slice(8));
  if (!routine) return { repeat: "weekly", days: [], date };
  if (routine.month_day) return { repeat: "monthly", days: [], date };
  const daily = routine.weekdays.length === EVERY_DAY.length;
  return { repeat: daily ? "daily" : "weekly", days: routine.weekdays, date };
}

export function repeatProblem({ repeat, days, date }: RepeatDraft) {
  if (repeat === "monthly" && (date < 1 || date > 31)) return "Tanggal harus 1 sampai 31.";
  return repeat === "weekly" && days.length === 0 ? "Pilih minimal satu hari." : null;
}

export function repeatInput({ repeat, days, date }: RepeatDraft) {
  return {
    weekdays: { daily: EVERY_DAY, weekly: days, monthly: [] }[repeat],
    month_day: repeat === "monthly" ? date : null,
  };
}

type Props = { draft: RepeatDraft; onChange: (draft: RepeatDraft) => void };

export function RepeatFields({ draft, onChange }: Props) {
  const { repeat, days, date } = draft;

  return (
    <>
      <ChoiceChips
        legend="Berulang"
        name="repeat"
        options={REPEATS}
        value={repeat}
        onChange={(next) => onChange({ ...draft, repeat: next })}
      />
      {repeat === "weekly" && (
        <DayChips legend="Hari" days={days} onChange={(next) => onChange({ ...draft, days: next })} />
      )}
      {repeat === "monthly" && (
        <label className="flex flex-col gap-1.5 text-[13px] text-ink-2">
          Tanggal
          <input
            type="number"
            inputMode="numeric"
            className="field tabular"
            value={date || ""}
            onChange={(event) => onChange({ ...draft, date: Math.trunc(Number(event.target.value)) })}
          />
          {date > 28 && <span>Di bulan yang lebih pendek, jatuh di hari terakhirnya.</span>}
        </label>
      )}
    </>
  );
}
