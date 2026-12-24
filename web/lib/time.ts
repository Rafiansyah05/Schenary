const ZONE = "Asia/Jakarta";
const DAY_MS = 86_400_000;

const dateKey = new Intl.DateTimeFormat("en-CA", { timeZone: ZONE, dateStyle: "short" });
const clock = new Intl.DateTimeFormat("id-ID", { timeZone: ZONE, hour: "2-digit", minute: "2-digit" });
const shortDate = new Intl.DateTimeFormat("id-ID", {
  timeZone: ZONE,
  weekday: "short",
  day: "numeric",
  month: "short",
});

const longDate = new Intl.DateTimeFormat("id-ID", {
  timeZone: ZONE,
  weekday: "long",
  day: "numeric",
  month: "short",
});
const dayMonth = new Intl.DateTimeFormat("id-ID", { timeZone: ZONE, day: "numeric", month: "short" });

export function today() {
  return dateKey.format(new Date());
}

export function dayOf(iso: string) {
  return dateKey.format(new Date(iso));
}

export function addDays(day: string, count: number) {
  return new Date(Date.parse(day) + count * DAY_MS).toISOString().slice(0, 10);
}

export function mondayOf(day: string) {
  return addDays(day, -((new Date(day).getUTCDay() + 6) % 7));
}

export function longDay(day: string) {
  return longDate.format(new Date(day));
}

export function weekRange(monday: string) {
  return `${dayMonth.format(new Date(monday))} – ${dayMonth.format(new Date(addDays(monday, 6)))}`;
}

export function timeOf(iso: string) {
  return clock.format(new Date(iso));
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
  return names[days] ?? shortDate.format(new Date(day));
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
  if (!iso) return "";
  const at = new Date(iso);
  return `${dateKey.format(at)}T${clock.format(at).replace(".", ":")}`;
}

export function fromInput(value: string) {
  return value ? new Date(`${value}:00+07:00`).toISOString() : null;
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
