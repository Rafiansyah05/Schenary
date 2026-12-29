import type { BusyWindow, WorkWindow } from "./types";

export type Range = { start: string; end: string };

export type WeekHours = { days: number[]; same: boolean; ranges: Record<number, Range[]> };

export type BusyGroup = Range & { label: string; days: number[] };

export const WEEKDAYS = ["Senin", "Selasa", "Rabu", "Kamis", "Jumat", "Sabtu", "Minggu"].map((long, index) => ({
  value: index + 1,
  short: long.slice(0, 3),
  long,
}));

const FIRST_RANGE: Range = { start: "09:00", end: "17:00" };
const DAY_MINUTES = 24 * 60;
const WEEK_MINUTES = 7 * DAY_MINUTES;

export const DEFAULT_WEEK: WeekHours = {
  days: [1, 2, 3, 4, 5],
  same: true,
  ranges: everyDay([FIRST_RANGE]),
};

export function everyDay(ranges: Range[]): WeekHours["ranges"] {
  return Object.fromEntries(WEEKDAYS.map(({ value }) => [value, ranges]));
}

export function rangesOf({ ranges }: WeekHours, day: number) {
  return ranges[day] ?? [FIRST_RANGE];
}

export function sharedRanges(week: WeekHours) {
  return rangesOf(week, week.days[0] ?? 1);
}

export function toRange({ start, end }: Range): Range {
  return { start: start.slice(0, 5), end: end.slice(0, 5) };
}

function rangeOf(window: WorkWindow): Range {
  return toRange({ start: window.start_time, end: window.end_time });
}

function key(ranges: Range[]) {
  return ranges.map(showRange).join(", ");
}

export function showRange({ start, end }: Range) {
  return `${start}–${end}`.replaceAll(":", ".");
}

export function toWeek(windows: WorkWindow[]): WeekHours {
  const ranges: Record<number, Range[]> = {};
  for (const window of windows) {
    (ranges[window.weekday] ??= []).push(rangeOf(window));
  }
  const days = Object.keys(ranges).map(Number);
  const week = { days, same: true, ranges };
  const shared = sharedRanges(week);
  return {
    days,
    same: days.every((day) => key(rangesOf(week, day)) === key(shared)),
    ranges: { ...everyDay(shared), ...ranges },
  };
}

export function toWindows(week: WeekHours): WorkWindow[] {
  return week.days.flatMap((weekday) =>
    rangesOf(week, weekday).map(({ start, end }) => ({ weekday, start_time: start, end_time: end })),
  );
}

export function toggleDay(days: number[], day: number) {
  return days.includes(day) ? days.filter((other) => other !== day) : [...days, day].sort((a, b) => a - b);
}

function minutesOf(time: string) {
  const [hour = 0, minute = 0] = time.split(":").map(Number);
  return hour * 60 + minute;
}

export function nextRange(ranges: Range[]): Range {
  const last = ranges.at(-1);
  if (!last) return FIRST_RANGE;
  const after = (minutes: number) => {
    const total = (minutesOf(last.end) + minutes) % DAY_MINUTES;
    return `${String(Math.floor(total / 60)).padStart(2, "0")}:${String(total % 60).padStart(2, "0")}`;
  };
  return { start: after(60), end: after(180) };
}

export function endsNextDay({ start, end }: Range) {
  return Boolean(end) && end < start;
}

export function rangeProblem({ start, end }: Range) {
  if (!start || !end) return "Isi jam mulai dan jam selesai.";
  return start === end ? "Jam mulai dan selesai tidak boleh sama." : null;
}

export function weekProblem(week: WeekHours) {
  if (week.days.length === 0) return "Pilih minimal satu hari aktif.";
  const windows = week.days.flatMap((day) => rangesOf(week, day).map((range) => ({ day, range })));
  const problem = windows.map(({ range }) => rangeProblem(range)).find(Boolean);
  if (problem) return problem;
  const spans = windows
    .map(({ day, range }) => {
      const midnight = (day - 1) * DAY_MINUTES;
      return {
        from: midnight + minutesOf(range.start),
        to: midnight + minutesOf(range.end) + (endsNextDay(range) ? DAY_MINUTES : 0),
      };
    })
    .sort((a, b) => a.from - b.from);
  const overlaps = spans.some(({ to }, index) => {
    const next = spans[index + 1]?.from ?? (spans[0]?.from ?? 0) + WEEK_MINUTES;
    return to > next;
  });
  return overlaps ? "Ada jam yang bertumpuk." : null;
}

export function showDays(days: number[]) {
  if (days.length === WEEKDAYS.length) return "Tiap hari";
  const names = WEEKDAYS.filter(({ value }) => days.includes(value)).map(({ short }) => short);
  const consecutive = Math.max(...days) - Math.min(...days) === days.length - 1;
  return days.length > 2 && consecutive ? `${names[0]}–${names.at(-1)}` : names.join(", ");
}

export function summarize(windows: WorkWindow[]) {
  const week = toWeek(windows);
  const groups = new Map<string, number[]>();
  for (const day of week.days) {
    const hours = key(rangesOf(week, day));
    groups.set(hours, [...(groups.get(hours) ?? []), day]);
  }
  return [...groups].map(([hours, group]) => ({ days: showDays(group), hours }));
}

export function toBusyGroups(windows: BusyWindow[]): BusyGroup[] {
  const groups = new Map<string, BusyGroup>();
  for (const window of windows) {
    const range = rangeOf(window);
    const id = `${window.label} ${showRange(range)}`;
    const group = groups.get(id) ?? { ...range, label: window.label, days: [] };
    group.days.push(window.weekday);
    groups.set(id, group);
  }
  return [...groups.values()];
}

export function fromBusyGroups(groups: BusyGroup[]): BusyWindow[] {
  return groups.flatMap(({ label, start, end, days }) =>
    days.map((weekday) => ({ label, weekday, start_time: start, end_time: end })),
  );
}
