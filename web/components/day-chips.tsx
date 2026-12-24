import { WEEKDAYS, toggleDay } from "@/lib/hours";

type Props = { legend: string; days: number[]; onChange: (days: number[]) => void };

export function DayChips({ legend, days, onChange }: Props) {
  return (
    <fieldset>
      <legend className="mb-1.5 text-[13px] text-ink-2">{legend}</legend>
      <div className="grid grid-cols-4 gap-1.5 min-[390px]:grid-cols-7">
        {WEEKDAYS.map(({ value, short, long }) => (
          <label key={value} className="chip">
            <input
              type="checkbox"
              className="sr-only"
              aria-label={long}
              checked={days.includes(value)}
              onChange={() => onChange(toggleDay(days, value))}
            />
            {short}
          </label>
        ))}
      </div>
    </fieldset>
  );
}
