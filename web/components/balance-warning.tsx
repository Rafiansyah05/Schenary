import { dollars } from "@/lib/time";
import type { Usage } from "@/lib/types";
import { LateIcon } from "./icons";

export function BalanceWarning({ usage }: { usage: Usage | null }) {
  if (!usage?.low || usage.balance_usd === null) return null;

  return (
    <p role="status" className="mb-3 flex items-center gap-1.5 text-warning">
      <LateIcon />
      {usage.balance_usd > 0
        ? `Saldo AI hampir habis, sisa ${dollars(usage.balance_usd)}.`
        : "Saldo AI habis. Isi ulang di DeepSeek."}
    </p>
  );
}
