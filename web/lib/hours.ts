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
const LAST_MINUTE = 23 * 60 + 59;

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

export function nextRange(ranges: Range[]): Range {
  const last = ranges.at(-1);
  if (!last) return FIRST_RANGE;
  const [hour = 0, minute = 0] = last.end.split(":").map(Number);
  const start = Math.min(hour * 60 + minute + 60, LAST_MINUTE - 60);
  const show = (total: number) =>
    `${String(Math.floor(total / 60)).padStart(2, "0")}:${String(total % 60).padStart(2, "0")}`;
  return { start: show(start), end: show(Math.min(start + 120, LAST_MINUTE)) };
}

export function rangeProblem(ranges: Range[]) {
  if (ranges.some(({ start, end }) => !start || !end)) return "Isi jam mulai dan jam selesai.";
  if (ranges.some(({ start, end }) => end <= start)) return "Jam selesai harus setelah jam mulai.";
  const sorted = [...ranges].sort((a, b) => a.start.localeCompare(b.start));
  return sorted.some((range, index) => range.start < (sorted[index - 1]?.end ?? ""))
    ? "Ada jam yang bertumpuk."
    : null;
}

export function weekProblem(week: WeekHours) {
  if (week.days.length === 0) return "Pilih minimal satu hari kerja.";
  return week.days.map((day) => rangeProblem(rangesOf(week, day))).find(Boolean) ?? null;
}

export function showDays(days: number[]) {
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
