"use client";

import { moment, timeOf } from "@/lib/time";
import type { Block } from "@/lib/types";
import { BlockActions } from "./block-actions";
import { useOverlays } from "./overlays";
import { Sheet } from "./sheet";

type Props = { block: Block; onClose: () => void };

export function BlockSheet({ block, onClose }: Props) {
  const { editTaskOf } = useOverlays();

  return (
    <Sheet title="Jadwal" onClose={onClose}>
      <div className="overflow-y-auto px-5 pt-1 pb-[max(20px,env(safe-area-inset-bottom))]">
        <h3 className="text-xl font-medium break-words">{block.title}</h3>
        <p className="tabular mt-1 mb-6 text-ink-2">
          {moment(block.starts_at)} – {timeOf(block.ends_at)}
        </p>
        <BlockActions block={block} onFinish={onClose} />
        <button type="button" className="quiet mt-3 -ml-3" onClick={() => editTaskOf(block)}>
          Ubah tugas
        </button>
      </div>
    </Sheet>
  );
}
