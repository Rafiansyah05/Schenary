"use client";

import { type FormEvent, useEffect, useRef, useState } from "react";
import { type Turn, isWaiting } from "@/lib/turns";
import type { Answer, Choice, Stuck, Task } from "@/lib/types";
import { speak } from "@/lib/voice";
import { Composer } from "./composer";
import { WaveIcon } from "./icons";
import { Sheet } from "./sheet";
import { StuckCard } from "./stuck-card";
import { TaskMeta } from "./task-meta";

type Props = {
  turns: Turn[];
  onSend: (text: string) => void;
  onVoice: (audio: Blob) => void;
  onRetry: (turn: Turn) => void;
  onCorrect: (turn: Turn, text: string) => void;
  onEdit: (task: Task) => void;
  onCancelTask: (turn: Turn, answer: Answer, task: Task) => void;
  onArrange: (turn: Turn, answer: Answer, stuck: Stuck, choice: Choice) => Promise<void>;
  onClose: () => void;
};

export function Conversation({
  turns,
  onSend,
  onVoice,
  onRetry,
  onCorrect,
  onEdit,
  onCancelTask,
  onArrange,
  onClose,
}: Props) {
  const end = useRef<HTMLDivElement>(null);
  const last = turns.at(-1);
  const busy = isWaiting(last);

  useEffect(() => {
    end.current?.scrollIntoView({ block: "end" });
  }, [turns]);

  return (
    <Sheet title="Percakapan" onClose={onClose}>
      <div className="flex flex-col gap-5 overflow-y-auto px-5 py-4" aria-live="polite">
        {turns.map((turn) => (
          <div key={turn.id} className="flex flex-col gap-3">
            <Words turn={turn} onCorrect={turn === last && !busy ? (text) => onCorrect(turn, text) : undefined} />
            {turn.answer && (
              <Reply
                answer={turn.answer}
                onEdit={onEdit}
                onCancelTask={(answer, task) => onCancelTask(turn, answer, task)}
                onArrange={(answer, stuck, choice) => onArrange(turn, answer, stuck, choice)}
                onClose={onClose}
              />
            )}
            {turn.error && (
              <div role="alert" className="flex items-center justify-between gap-3">
                <p className="text-danger">{turn.error}</p>
                <button type="button" className="quiet shrink-0" onClick={() => onRetry(turn)}>
                  Kirim lagi
                </button>
              </div>
            )}
            {isWaiting(turn) && <p className="waiting text-ink-2">Memproses</p>}
          </div>
        ))}
        <div ref={end} />
      </div>
      <div className="px-5 pt-1 pb-[max(20px,env(safe-area-inset-bottom))]">
        <Composer label={last?.answer?.asking ? "Jawab" : "Tulis lagi"} busy={busy} onSend={onSend} onVoice={onVoice} />
      </div>
    </Sheet>
  );
}

type WordsProps = { turn: Turn; onCorrect?: (text: string) => void };

function Words({ turn, onCorrect }: WordsProps) {
  const [draft, setDraft] = useState<string | null>(null);
  const bubble = "max-w-[85%] self-end rounded-2xl rounded-br-md bg-surface-2 px-4 py-2.5";

  function onSubmit(event: FormEvent) {
    event.preventDefault();
    const text = draft?.trim();
    setDraft(null);
    if (text && text !== turn.text) onCorrect?.(text);
  }

  if (turn.text === undefined) {
    return (
      <p className={bubble}>
        <span className="sr-only">Pesan suara</span>
        <WaveIcon />
      </p>
    );
  }
  if (draft !== null) {
    return (
      <form className="flex flex-col gap-2" onSubmit={onSubmit}>
        <textarea
          autoFocus
          aria-label="Perbaiki teks"
          className="field field-sizing-content max-h-36 resize-none py-[11px]"
          maxLength={2000}
          value={draft}
          onChange={(event) => setDraft(event.target.value)}
        />
        <div className="flex justify-end gap-2">
          <button type="button" className="quiet" onClick={() => setDraft(null)}>
            Batal
          </button>
          <button type="submit" className="secondary px-5" disabled={!draft.trim()}>
            Kirim ulang
          </button>
        </div>
      </form>
    );
  }
  return (
    <div className="flex flex-col items-end">
      <p className={`${bubble} break-words whitespace-pre-wrap`}>{turn.text}</p>
      {turn.audio && onCorrect && (
        <button type="button" className="quiet -mb-2" onClick={() => setDraft(turn.text ?? "")}>
          Perbaiki
        </button>
      )}
    </div>
  );
}

type ReplyProps = {
  answer: Answer;
  onEdit: (task: Task) => void;
  onCancelTask: (answer: Answer, task: Task) => void;
  onArrange: (answer: Answer, stuck: Stuck, choice: Choice) => Promise<void>;
  onClose: () => void;
};

function Reply({ answer, onEdit, onCancelTask, onArrange, onClose }: ReplyProps) {
  return (
    <>
      <div className="flex items-start gap-1">
        <p className="min-w-0 grow text-base break-words">{answer.reply}</p>
        {answer.mode === "voice" && (
          <button
            type="button"
            className="quiet -mt-2.5 shrink-0"
            aria-label="Dengarkan lagi"
            onClick={() => void speak(answer.reply)}
          >
            <WaveIcon />
          </button>
        )}
      </div>
      {answer.tasks.map((task) => (
        <article key={task.id} className="rounded-card border border-line bg-bg px-4 pt-3 pb-1.5">
          <h3 className="text-base font-medium break-words">{task.title}</h3>
          <TaskMeta task={task} />
          <div className="mt-1 -ml-3 flex gap-1">
            <button type="button" className="quiet" onClick={() => onEdit(task)}>
              Ubah
            </button>
            <button type="button" className="quiet" onClick={() => onCancelTask(answer, task)}>
              Batalkan
            </button>
          </div>
        </article>
      ))}
      {answer.stuck.map((stuck) => (
        <StuckCard
          key={stuck.task.id}
          stuck={stuck}
          onArrange={(choice) => onArrange(answer, stuck, choice)}
          onEdit={onEdit}
          onLeave={onClose}
        />
      ))}
    </>
  );
}
