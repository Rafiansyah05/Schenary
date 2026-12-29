"use client";

import { type Range, WEEKDAYS, type WeekHours, endsNextDay, everyDay, nextRange, rangesOf, sharedRanges } from "@/lib/hours";
import { Check } from "./check";
import { CloseIcon } from "./icons";

type Props = { week: WeekHours; onChange: (week: WeekHours) => void };

export function HoursEditor({ week, onChange }: Props) {
  const shared = sharedRanges(week);

  function toggleSame() {
    onChange({ ...week, same: !week.same, ranges: week.same ? week.ranges : everyDay(shared) });
  }

  return (
    <div className="flex flex-col gap-5">
      {week.days.length > 1 && (
        <Check checked={week.same} onChange={toggleSame}>
          Samakan semua hari
        </Check>
      )}
      {week.same ? (
        <RangeList
          name="semua hari"
          ranges={shared}
          onChange={(ranges) => onChange({ ...week, ranges: everyDay(ranges) })}
        />
      ) : (
        WEEKDAYS.filter(({ value }) => week.days.includes(value)).map(({ value, long }) => (
          <section key={value}>
            <h3 className="mb-1.5 text-[13px] text-ink-2">{long}</h3>
            <RangeList
              name={long}
              ranges={rangesOf(week, value)}
              onChange={(ranges) => onChange({ ...week, ranges: { ...week.ranges, [value]: ranges } })}
            />
          </section>
        ))
      )}
    </div>
  );
}

type RangeListProps = { name: string; ranges: Range[]; onChange: (ranges: Range[]) => void };

function RangeList({ name, ranges, onChange }: RangeListProps) {
  return (
    <div className="flex flex-col gap-2">
      {ranges.map((range, index) => (
        <div key={index} className="flex items-start gap-2">
          <RangeFields
            name={`${name}, rentang ${index + 1}`}
            range={range}
            onChange={(next) => onChange(ranges.map((other, at) => (at === index ? next : other)))}
          />
          {ranges.length > 1 && (
            <button
              type="button"
              className="quiet -mr-2 shrink-0 px-2"
              aria-label={`Hapus rentang ${index + 1}, ${name}`}
              onClick={() => onChange(ranges.filter((_, at) => at !== index))}
            >
              <CloseIcon />
            </button>
          )}
        </div>
      ))}
      <button
        type="button"
        className="quiet -ml-3 self-start"
        onClick={() => onChange([...ranges, nextRange(ranges)])}
      >
        + Rentang
      </button>
    </div>
  );
}

type RangeFieldsProps = { name: string; range: Range; onChange: (range: Range) => void };

export function RangeFields({ name, range, onChange }: RangeFieldsProps) {
  return (
    <div className="min-w-0 flex-1">
      <div className="flex items-center gap-2">
        <input
          type="time"
          className="field tabular min-w-0"
          aria-label={`Mulai, ${name}`}
          value={range.start}
          onChange={(event) => onChange({ ...range, start: event.target.value })}
        />
        <span aria-hidden="true" className="text-ink-2">
          –
        </span>
        <input
          type="time"
          className="field tabular min-w-0"
          aria-label={`Selesai, ${name}`}
          value={range.end}
          onChange={(event) => onChange({ ...range, end: event.target.value })}
        />
      </div>
      {endsNextDay(range) && <p className="mt-1.5 text-[13px] text-ink-2">Selesai keesokan harinya.</p>}
    </div>
  );
}
