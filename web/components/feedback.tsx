import { addDays, today } from "@/lib/time";

const ROUTINE_DAYS = 31;

type FailureProps = { message: string; onRetry: () => Promise<void> };

export function Failure({ message, onRetry }: FailureProps) {
  return (
    <div role="alert" className="mb-3 flex items-center justify-between gap-3">
      <p className="text-danger">{message}</p>
      <button type="button" className="quiet shrink-0" onClick={() => void onRetry()}>
        Muat ulang
      </button>
    </div>
  );
}

export function NoSchedule({ day }: { day: string }) {
  return (
    <p className="text-ink-2">
      Belum ada jadwal.{day > addDays(today(), ROUTINE_DAYS) && " Rutinitas baru muncul sebulan sebelumnya."}
    </p>
  );
}

export function Skeleton({ label }: { label: string }) {
  return (
    <div role="status" className="flex flex-col gap-3">
      <span className="sr-only">{label}</span>
      {[0, 1, 2].map((row) => (
        <div key={row} className="waiting h-[74px] rounded-card bg-surface" />
      ))}
    </div>
  );
}
