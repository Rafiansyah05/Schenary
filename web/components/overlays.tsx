"use client";

import dynamic from "next/dynamic";
import { type ReactNode, createContext, useCallback, useContext, useEffect, useMemo, useState } from "react";
import { api, messageOf } from "@/lib/api";
import { findTask } from "@/lib/data";
import { notify } from "@/lib/notice";
import { useTurns } from "@/lib/turns";
import type { Block, Task } from "@/lib/types";

const BlockSheet = dynamic(() => import("./block-sheet").then((module) => module.BlockSheet));
const Conversation = dynamic(() => import("./conversation").then((module) => module.Conversation));
const TaskEditor = dynamic(() => import("./task-editor").then((module) => module.TaskEditor));

type Actions = {
  sendText: (text: string) => void;
  sendVoice: (audio: Blob) => void;
  editTask: (task: Task) => void;
  editTaskOf: (block: Block) => void;
  openBlock: (block: Block) => void;
};

const Context = createContext<Actions | null>(null);

export function useOverlays() {
  const actions = useContext(Context);
  if (!actions) throw new Error("useOverlays harus dipakai di dalam Overlays");
  return actions;
}

async function findBlock(id: string) {
  try {
    const { current, late, next } = await api.today();
    const found = [current, ...late, ...next].find((block) => block?.id === id);
    if (!found) notify("Jadwal ini sudah berubah.");
    return found;
  } catch (error) {
    notify(messageOf(error), true);
  }
}

export function Overlays({ children }: { children: ReactNode }) {
  const { turns, sendText, sendVoice, clear, retry, correct, cancelTask, arrange } = useTurns();
  const [editing, setEditing] = useState<Task | null>(null);
  const [block, setBlock] = useState<Block | null>(null);

  const editTask = useCallback((task: Task) => {
    clear();
    setBlock(null);
    setEditing(task);
  }, [clear]);

  const editTaskOf = useCallback(
    async (wanted: Block) => {
      const task = await findTask(wanted.task_id);
      if (task) editTask(task);
      else notify("Tugas ini tidak ditemukan. Muat ulang.", true);
    },
    [editTask],
  );

  useEffect(() => {
    const show = (id: string) => void findBlock(id).then((found) => found && setBlock(found));
    const wanted = new URLSearchParams(window.location.search).get("blok");
    if (wanted) {
      window.history.replaceState(null, "", window.location.pathname);
      show(wanted);
    }
    const onMessage = ({ data }: MessageEvent<{ block?: string }>) => {
      if (data.block) show(data.block);
    };
    navigator.serviceWorker?.addEventListener("message", onMessage);
    return () => navigator.serviceWorker?.removeEventListener("message", onMessage);
  }, []);

  const actions = useMemo<Actions>(
    () => ({ sendText, sendVoice, editTask, editTaskOf: (wanted) => void editTaskOf(wanted), openBlock: setBlock }),
    [sendText, sendVoice, editTask, editTaskOf],
  );

  return (
    <Context value={actions}>
      {children}
      {turns.length > 0 && (
        <Conversation
          turns={turns}
          onSend={sendText}
          onVoice={sendVoice}
          onRetry={retry}
          onCorrect={correct}
          onEdit={editTask}
          onCancelTask={cancelTask}
          onArrange={arrange}
          onClose={clear}
        />
      )}
      {block && <BlockSheet block={block} onClose={() => setBlock(null)} />}
      {editing && <TaskEditor task={editing} onClose={() => setEditing(null)} />}
    </Context>
  );
}
