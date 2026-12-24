"use client";

import { useState } from "react";
import { actOnBlock } from "@/lib/data";
import type { Block, BlockAction } from "@/lib/types";
import { DoneIcon, SnoozeIcon, StartIcon } from "./icons";

const MAX_SNOOZE = 2;
const ACTIONS = [
  { action: "start", label: "Kerjakan", icon: <StartIcon /> },
  { action: "done", label: "Selesai", icon: <DoneIcon size={22} /> },
  { action: "snooze", label: "Nanti", icon: <SnoozeIcon /> },
] as const;

type Props = { block: Block; compact?: boolean; onFinish?: () => void };

export function BlockActions({ block, compact = false, onFinish }: Props) {
  const [busy, setBusy] = useState(false);
  const working = block.status === "in_progress";
  const shown = ACTIONS.filter(({ action }) => {
    if (action === "start") return !working;
    return action === "done" || block.snooze_count < MAX_SNOOZE;
  });

  async function run(action: BlockAction) {
    setBusy(true);
    await actOnBlock(block.id, action);
    setBusy(false);
    onFinish?.();
  }

  function look(action: BlockAction) {
    if (compact) return "secondary size-11 min-h-11";
    if (action === "snooze") return "quiet";
    return `${action === shown[0]?.action ? "primary" : "secondary"} px-6`;
  }

  return (
    <div className={`flex items-center gap-2 ${compact ? "shrink-0" : "flex-wrap"}`}>
      {shown.map(({ action, label, icon }) => (
        <button
          key={action}
          type="button"
          className={look(action)}
          aria-label={compact ? label : undefined}
          title={compact ? label : undefined}
          disabled={busy}
          onClick={() => void run(action)}
        >
          {compact ? icon : label}
        </button>
      ))}
    </div>
  );
}
