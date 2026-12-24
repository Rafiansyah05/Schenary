"use client";

import { type ReactNode, useCallback, useEffect, useRef, useState } from "react";
import { useAccess } from "@/lib/access";
import { todayData } from "@/lib/data";
import { type Shape, setShape, showReminder } from "@/lib/desktop";
import { listenForChanges } from "@/lib/events";
import { useNotice } from "@/lib/notice";
import { isRecording } from "@/lib/recorder";
import { refreshVisible, useResource } from "@/lib/resource";
import { addDays, dayOf, isPast, moment, timeOf, timeRange, today } from "@/lib/time";
import { type Turn, isWaiting, useTurns } from "@/lib/turns";
import type { Block } from "@/lib/types";
import { stopSpeaking, unlockVoice } from "@/lib/voice";
import { Agenda } from "./agenda";
import { BlockActions } from "./block-actions";
import { Composer } from "./composer";
import { ChevronIcon, CloseIcon, LateIcon, MicIcon, ScheduleIcon } from "./icons";
import { Login } from "./login";
import { StuckChoices } from "./stuck-card";

const EVERY_MINUTE = 60_000;
const READ_FOR_MS = 10_000;
const SIDE = "flex h-full w-11 shrink-0 items-center justify-center -outline-offset-2 hover:bg-surface-2 active:opacity-70";

const DAYS = [
  { label: "Hari ini", ahead: 0 },
  { label: "Besok", ahead: 1 },
];

type Tuck = { tucked: boolean; onTuck: (tucked: boolean) => void };

export function Island() {
  const access = useAccess();
  const [tucked, setTucked] = useState(false);

  if (access === "checking") return null;
  const tuck = { tucked, onTuck: setTucked };
  return access === "in" ? <Schedule {...tuck} /> : <SignedOut {...tuck} />;
}

function Frame({ shape, late = false, children }: { shape: Shape; late?: boolean; children: ReactNode }) {
  useEffect(() => setShape(shape), [shape]);

  return (
    <div className="island" data-shape={shape} data-late={late}>
      {children}
    </div>
  );
}

function Handle({ late = false, onOpen }: { late?: boolean; onOpen: () => void }) {
  return (
    <Frame shape="tucked" late={late}>
      <button
        type="button"
        className={`flex h-full w-full items-center justify-center -outline-offset-2 hover:bg-surface-2 ${
          late ? "text-warning" : "text-ink-2"
        }`}
        aria-label={late ? "Buka Schenary, ada jadwal terlewat" : "Buka Schenary"}
        onClick={onOpen}
      >
        <ChevronIcon down />
      </button>
    </Frame>
  );
}

type CapsuleProps = { late?: boolean; onTuck: () => void; onOpen: () => void; children: ReactNode; end?: ReactNode };

function Capsule({ late, onTuck, onOpen, children, end }: CapsuleProps) {
  return (
    <Frame shape="idle" late={late}>
      <div className="flex h-full items-center">
        <button type="button" className={`${SIDE} text-ink-2`} aria-label="Sembunyikan" onClick={onTuck}>
          <ChevronIcon />
        </button>
        <button
          type="button"
          className="flex h-full min-w-0 grow items-center gap-2.5 px-1.5 text-left text-[13px] -outline-offset-2 hover:bg-surface"
          onClick={onOpen}
        >
          {children}
        </button>
        {end}
      </div>
    </Frame>
  );
}

function useEscape(onEscape: () => void) {
  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key === "Escape") onEscape();
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [onEscape]);
}

function SignedOut({ tucked, onTuck }: Tuck) {
  const [open, setOpen] = useState(false);
  const close = useCallback(() => setOpen(false), []);
  useEscape(close);

  if (tucked) return <Handle onOpen={() => onTuck(false)} />;
  if (open) {
    return (
      <Frame shape="login">
        <Login />
      </Frame>
    );
  }
  return (
    <Capsule onTuck={() => onTuck(true)} onOpen={() => setOpen(true)}>
      Masuk ke Schenary
    </Capsule>
  );
}

function Schedule({ tucked, onTuck }: Tuck) {
  const { data, error } = useResource(todayData, EVERY_MINUTE);
  const { turns, sendText, sendVoice, clear, retry, arrange } = useTurns();
  const [open, setOpen] = useState<"text" | "voice" | null>(null);
  const [ahead, setAhead] = useState<number | null>(null);
  const panel = useRef<HTMLElement>(null);
  const block = data && (data.current ?? data.late[0] ?? data.next[0]);
  const late = block?.status === "planned" && isPast(block.ends_at);
  const turn = turns.at(-1);
  const waiting = isWaiting(turn);
  const unfinished = waiting || Boolean(turn?.error);

  const close = useCallback(() => {
    setOpen(null);
    setAhead(null);
    clear();
  }, [clear]);
  useEscape(close);

  useEffect(() => {
    return listenForChanges({
      onChange: () => void refreshVisible(),
      onReminder: showReminder,
      whileHidden: true,
    });
  }, []);

  useEffect(() => {
    const leave = () => {
      const draft = panel.current?.querySelector("textarea")?.value;
      if (!unfinished && !draft && !isRecording()) close();
    };
    const away = turn?.answer && !turn.answer.asking && !document.hasFocus();
    const timer = away ? setTimeout(leave, READ_FOR_MS) : undefined;
    window.addEventListener("blur", leave);
    return () => {
      clearTimeout(timer);
      window.removeEventListener("blur", leave);
    };
  }, [close, turn, unfinished]);

  if (tucked) return <Handle late={late} onOpen={() => onTuck(false)} />;
  if (open) {
    const answered = turn && !waiting;
    const reply = turn?.answer?.stuck.length ? "choices" : "answer";
    const resting = ahead !== null ? "agenda" : block ? "open" : "compose";
    return (
      <Frame shape={answered ? reply : resting} late={late}>
        <section ref={panel} aria-label="Schenary" className="flex h-full flex-col justify-between gap-2.5 p-3">
          {answered ? (
            <Reply turn={turn} onRetry={retry} onArrange={arrange} onClose={close} />
          ) : (
            <>
              {block && <Current block={block} late={late} onFinish={close} />}
              <DayPicker ahead={ahead} onPick={setAhead} />
              {ahead !== null && <Agenda day={addDays(today(), ahead)} />}
            </>
          )}
          <Composer
            label={turn?.answer?.asking ? "Jawab" : "Tulis tugas"}
            busy={waiting}
            size="small"
            opensWith={open}
            onSend={sendText}
            onVoice={sendVoice}
          />
        </section>
      </Frame>
    );
  }
  return (
    <Capsule
      late={late}
      onTuck={() => onTuck(true)}
      onOpen={() => setOpen("text")}
      end={
        <button
          type="button"
          className={`${SIDE} text-green-light`}
          aria-label="Rekam suara"
          onClick={() => {
            stopSpeaking();
            unlockVoice();
            setOpen("voice");
          }}
        >
          <MicIcon />
        </button>
      }
    >
      <Summary block={block} active={block?.id === data?.current?.id} late={late} failed={Boolean(error)} />
    </Capsule>
  );
}

function Current({ block, late, onFinish }: { block: Block; late?: boolean; onFinish: () => void }) {
  return (
    <div className="flex items-center gap-3 pl-1.5">
      <div className="min-w-0 grow">
        <h1 className="truncate text-base leading-snug font-medium" title={block.title}>
          {block.title}
        </h1>
        <p className={`tabular flex items-center gap-1.5 text-[13px] ${late ? "text-warning" : "text-ink-2"}`}>
          {late && <LateIcon />}
          {timeRange(block.starts_at, block.ends_at)}
        </p>
      </div>
      <BlockActions key={block.id} block={block} compact onFinish={onFinish} />
    </div>
  );
}

type DayPickerProps = { ahead: number | null; onPick: (ahead: number | null) => void };

function DayPicker({ ahead, onPick }: DayPickerProps) {
  const shown = ahead !== null;

  return (
    <div className="flex items-center justify-between">
      <button
        type="button"
        className="quiet gap-2 px-1.5"
        aria-expanded={shown}
        onClick={() => onPick(shown ? null : 0)}
      >
        <ScheduleIcon />
        {shown ? "Tutup jadwal" : "Lihat jadwal"}
      </button>
      {shown && (
        <div role="group" aria-label="Pilih hari" className="flex gap-1">
          {DAYS.map((day) => (
            <button
              key={day.label}
              type="button"
              className="quiet aria-pressed:bg-surface-2 aria-pressed:text-ink"
              aria-pressed={day.ahead === ahead}
              onClick={() => onPick(day.ahead)}
            >
              {day.label}
            </button>
          ))}
        </div>
      )}
    </div>
  );
}

type ReplyProps = {
  turn: Turn;
  onRetry: (turn: Turn) => void;
  onArrange: ReturnType<typeof useTurns>["arrange"];
  onClose: () => void;
};

function Reply({ turn, onRetry, onArrange, onClose }: ReplyProps) {
  const { answer, error } = turn;

  return (
    <div className="flex min-h-0 grow items-start gap-1 pl-1.5">
      <div className="h-full min-w-0 grow overflow-y-auto pt-2" aria-live="polite">
        {turn.audio && turn.text && (
          <p className="mb-1 truncate text-[13px] text-ink-2" title={turn.text}>
            {turn.text}
          </p>
        )}
        {error && (
          <div role="alert">
            <p className="text-danger">{error}</p>
            <button type="button" className="quiet -ml-3" onClick={() => onRetry(turn)}>
              Kirim lagi
            </button>
          </div>
        )}
        {answer && <p className="break-words">{answer.reply}</p>}
        {answer?.stuck.map((stuck) => (
          <StuckChoices
            key={stuck.task.id}
            stuck={stuck}
            onArrange={(choice) => onArrange(turn, answer, stuck, choice)}
          />
        ))}
      </div>
      <button type="button" className="quiet shrink-0 px-0" aria-label="Tutup" onClick={onClose}>
        <CloseIcon />
      </button>
    </div>
  );
}

type SummaryProps = { block: Block | null | undefined; active: boolean; late: boolean; failed: boolean };

function Summary({ block, active, late, failed }: SummaryProps) {
  const notice = useNotice();

  if (notice || (failed && !block)) {
    const warning = notice ? notice.failed : true;
    return (
      <span role="status" className={`flex min-w-0 items-center gap-2 ${warning ? "text-danger" : ""}`}>
        {warning && <LateIcon />}
        <span className="truncate">{notice?.text ?? "Tidak tersambung"}</span>
      </span>
    );
  }
  if (!block) return <span className="text-ink-2">Tambah jadwal</span>;
  return (
    <>
      {late ? (
        <span className="text-warning">
          <LateIcon />
        </span>
      ) : (
        <span className={`size-2 shrink-0 rounded-full ${active ? "bg-green" : "bg-ink-3"}`} />
      )}
      <span className="min-w-0 grow truncate font-medium">{block.title}</span>
      <span className={`tabular shrink-0 ${late ? "text-warning" : "text-ink-2"}`}>
        {dayOf(block.starts_at) === today() ? timeOf(block.starts_at) : moment(block.starts_at)}
      </span>
    </>
  );
}
