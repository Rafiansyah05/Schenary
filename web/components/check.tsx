import type { ReactNode } from "react";
import { DoneIcon } from "./icons";

type Props = { checked: boolean; disabled?: boolean; onChange: () => void; children: ReactNode };

export function Check({ checked, disabled = false, onChange, children }: Props) {
  return (
    <label className="flex min-h-11 items-center gap-3 has-disabled:opacity-45">
      <input type="checkbox" className="peer sr-only" checked={checked} disabled={disabled} onChange={onChange} />
      <span className="flex size-6 shrink-0 items-center justify-center rounded-md border-2 border-ink-3 text-transparent peer-checked:border-green peer-checked:bg-green peer-checked:text-on-green">
        <DoneIcon />
      </span>
      {children}
    </label>
  );
}
