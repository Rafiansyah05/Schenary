import type { Block } from "@/lib/types";
import { DoneIcon, LateIcon } from "./icons";

export function isMissed(block: Block) {
  return block.late || block.status === "missed";
}

export function BlockState({ block }: { block: Block }) {
  if (isMissed(block)) {
    return (
      <span className="flex items-center gap-1 text-warning">
        <LateIcon />
        Terlewat
      </span>
    );
  }
  if (block.status === "in_progress") return <span className="text-green-light">Sedang dikerjakan</span>;
  if (block.status === "done") {
    return (
      <span className="flex items-center gap-1 text-green">
        <DoneIcon />
        Selesai
      </span>
    );
  }
  return null;
}
