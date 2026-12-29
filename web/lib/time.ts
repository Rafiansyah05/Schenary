const DAY_MS = 86_400_000;
const FAR_DAYS = 300;

const dayFormat = (options: Intl.DateTimeFormatOptions) =>
  new Intl.DateTimeFormat("id-ID", { ...options, timeZone: "UTC" });
const dayMonth = dayFormat({ day: "numeric", month: "short" });
const shortDate = dayFormat({ weekday: "short", day: "numeric", month: "short" });
const farDate = dayFormat({ weekday: "short", day: "numeric", month: "short", year: "numeric" });
const longDate = dayFormat({ weekday: "long", day: "numeric", month: "short" });

function formatsIn(timeZone: string) {
  return {
    timeZone,
    dateKey: new Intl.DateTimeFormat("en-CA", { timeZone, dateStyle: "short" }),
    clock: new Intl.DateTimeFormat("id-ID", { timeZone, hour: "2-digit", minute: "2-digit" }),
    name: new Intl.DateTimeFormat("id-ID", { timeZone, timeZoneName: "short" }),
  };
}

let formats: ReturnType<typeof formatsIn> | undefined;

export function deviceZone() {
  return new Intl.DateTimeFormat().resolvedOptions().timeZone;
}

function local() {
  const zone = deviceZone();
  if (formats?.timeZone === zone) return formats;
  formats = formatsIn(zone);
  return formats;
}

export function zoneName() {
  const { name, timeZone } = local();
  return name.formatToParts().find(({ type }) => type === "timeZoneName")?.value ?? timeZone;
}

export function today() {
  return local().dateKey.format(new Date());
}

export function dayOf(iso: string) {
  return local().dateKey.format(new Date(iso));
}

export function addDays(day: string, count: number) {
  return new Date(Date.parse(day) + count * DAY_MS).toISOString().slice(0, 10);
}

export function weekdayOf(day: string) {
  return ((new Date(day).getUTCDay() + 6) % 7) + 1;
}

export function mondayOf(day: string) {
  return addDays(day, 1 - weekdayOf(day));
}

export function longDay(day: string) {
  return longDate.format(new Date(day));
}

export function weekRange(monday: string) {
  return `${dayMonth.format(new Date(monday))} – ${dayMonth.format(new Date(addDays(monday, 6)))}`;
}

export function timeOf(iso: string) {
  return local().clock.format(new Date(iso));
}

export function timeRange(from: string, to: string) {
  return `${timeOf(from)} – ${timeOf(to)}`;
}

export function momentInline(iso: string) {
  return moment(iso).replace(/^(Hari|Besok|Kemarin)/, (word) => word.toLowerCase());
}

export function dayName(day: string) {
  const days = (Date.parse(day) - Date.parse(today())) / DAY_MS;
  const names: Record<number, string> = { [-1]: "Kemarin", 0: "Hari ini", 1: "Besok" };
  return names[days] ?? (Math.abs(days) > FAR_DAYS ? farDate : shortDate).format(new Date(day));
}

export function moment(iso: string) {
  return `${dayName(dayOf(iso))} ${timeOf(iso)}`;
}

export function isPast(iso: string) {
  return Date.parse(iso) < Date.now();
}

export function duration(minutes: number) {
  const hours = Math.floor(minutes / 60);
  const rest = minutes % 60;
  return [hours && `${hours} jam`, rest && `${rest} menit`].filter(Boolean).join(" ");
}

export function toInput(iso: string | null) {
  return iso ? `${dayOf(iso)}T${timeOf(iso).replace(".", ":")}` : "";
}

export function fromInput(value: string) {
  return value ? new Date(value).toISOString() : null;
}

const money = new Intl.NumberFormat("id-ID", {
  style: "currency",
  currency: "USD",
  currencyDisplay: "narrowSymbol",
  minimumFractionDigits: 2,
  maximumFractionDigits: 2,
});
const compact = new Intl.NumberFormat("id-ID", { notation: "compact", maximumFractionDigits: 1 });

export function dollars(value: number) {
  return value > 0 && value < 0.01 ? `kurang dari ${money.format(0.01)}` : money.format(value);
}

export function short(value: number) {
  return compact.format(value);
}

export function percent(value: number) {
  return `${value > 0 ? "+" : ""}${value}%`;
}
