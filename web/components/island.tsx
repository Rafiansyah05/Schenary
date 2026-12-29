"use client";

import { type ReactNode, useCallback, useEffect, useRef, useState } from "react";
import { useAccess } from "@/lib/access";
import { findTask, settingsData, todayData } from "@/lib/data";
import { type Shape, setShape, showReminder } from "@/lib/desktop";
import { listenForChanges } from "@/lib/events";
import { notify, useNotice } from "@/lib/notice";
import { isRecording } from "@/lib/recorder";
import { refreshVisible, useResource } from "@/lib/resource";
import { addDays, dayName, dayOf, moment, timeOf, timeRange, today } from "@/lib/time";
import { type Turn, isWaiting, useTurns } from "@/lib/turns";
import type { Block, Task } from "@/lib/types";
import { stopSpeaking, unlockVoice } from "@/lib/voice";
import { useDeviceZone } from "@/lib/zone";
import { Agenda, EDIT_HINT } from "./agenda";
import { BlockActions } from "./block-actions";
import { Composer } from "./composer";
import { BackIcon, ChevronIcon, CloseIcon, LateIcon, MicIcon, ScheduleIcon } from "./icons";
import { Failure, Skeleton } from "./feedback";
import { Login } from "./login";
import { RoutineList } from "./routine-list";
import { SettingsSections } from "./settings-sections";
import { StuckChoices } from "./stuck-card";
import { TaskForm } from "./task-form";

const EVERY_MINUTE = 60_000;
const READ_FOR_MS = 10_000;
const SIDE = "flex h-full w-11 shrink-0 items-center justify-center -outline-offset-2 hover:bg-surface-2 active:opacity-70";

const ONE_LINE = 48;
const TALLER: Partial<Record<Shape, Shape>> = { compose: "open", open: "choices", answer: "choices" };

type View = "routines" | "settings";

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
        aria-label={late ? "Buka Schenary, ada jadwal lewat deadline" : "Buka Schenary"}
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

function hasSheet() {
  return document.querySelector("dialog[open]") !== null;
}

function useEscape(onEscape: () => void) {
  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key === "Escape" && !hasSheet()) onEscape();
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

function useTall() {
  const [tall, setTall] = useState(false);
  const measure = useCallback((element: HTMLElement | null) => {
    if (!element) return;
    const observer = new ResizeObserver(() => setTall(element.offsetHeight > ONE_LINE));
    observer.observe(element);
    return () => {
      observer.disconnect();
      setTall(false);
    };
  }, []);
  return { tall, measure };
}

function Schedule({ tucked, onTuck }: Tuck) {
  const { data, error } = useResource(todayData, EVERY_MINUTE);
  const { turns, sendText, sendVoice, clear, retry, arrange } = useTurns();
  const [open, setOpen] = useState<"text" | "voice" | null>(null);
  const [ahead, setAhead] = useState<number | null>(null);
  const [picked, setPicked] = useState<Block | null>(null);
  const [editing, setEditing] = useState<Task | null>(null);
  const [opening, setOpening] = useState(false);
  const [view, setView] = useState<View | null>(null);
  useDeviceZone();
  const notice = useNotice();
  const { tall, measure } = useTall();
  const panel = useRef<HTMLElement>(null);
  const block = data && (data.current ?? data.next[0]);
  const late = block?.late ?? false;
  const chosen = picked ?? block;
  const turn = turns.at(-1);
  const waiting = isWaiting(turn);
  const unfinished = waiting || Boolean(turn?.error);

  const close = useCallback(() => {
    setOpen(null);
    setAhead(null);
    setPicked(null);
    setEditing(null);
    setView(null);
    clear();
  }, [clear]);
  useEscape(close);

  function showDay(next: number | null) {
    setPicked(null);
    setAhead(next);
  }

  async function edit(block: Block) {
    if (opening) return;
    setOpening(true);
    const task = await findTask(block.task_id);
    setOpening(false);
    if (task) {
      setEditing(task);
      return;
    }
    setPicked(null);
    notify("Tugas ini belum bisa dibuka. Coba lagi.", true);
  }

  function finishEditing() {
    setEditing(null);
    setPicked(null);
  }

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
      if (!unfinished && !editing && !draft && !hasSheet() && !isRecording()) close();
    };
    const away = turn?.answer && !turn.answer.asking && !document.hasFocus();
    const timer = away ? setTimeout(leave, READ_FOR_MS) : undefined;
    window.addEventListener("blur", leave);
    return () => {
      clearTimeout(timer);
      window.removeEventListener("blur", leave);
    };
  }, [close, editing, turn, unfinished]);

  if (tucked) return <Handle late={late} onOpen={() => onTuck(false)} />;
  if (editing) {
    return (
      <Panel title="Ubah tugas" onClose={() => setEditing(null)}>
        <TaskForm task={editing} onClose={finishEditing} />
      </Panel>
    );
  }
  if (view) {
    return (
      <Panel title={view === "routines" ? "Rutinitas" : "Atur"} onClose={() => setView(null)}>
        <div className="min-h-0 grow overflow-y-auto px-5 pt-2 pb-5">
          {view === "routines" ? <RoutineList /> : <Preferences />}
        </div>
        {notice && (
          <div className="shrink-0 px-5 pt-3 pb-4">
            <Notice text={notice.text} failed={notice.failed} />
          </div>
        )}
      </Panel>
    );
  }
  if (open) {
    const answered = turn && !waiting;
    const reply = turn?.answer?.stuck.length ? "choices" : "answer";
    const resting = ahead !== null ? "agenda" : block || notice ? "open" : "compose";
    const shape = answered ? reply : resting;
    return (
      <Frame shape={(tall && TALLER[shape]) || shape} late={late}>
        <section ref={panel} aria-label="Schenary" className="flex h-full flex-col justify-between gap-2.5 p-3">
          {answered ? (
            <Reply turn={turn} onRetry={retry} onArrange={arrange} onClose={close} />
          ) : (
            <>
              {notice && !picked ? (
                <div className="flex min-h-11 items-center pl-1.5">
                  <Notice text={notice.text} failed={notice.failed} />
                </div>
              ) : (
                chosen && (
                  <Current
                    block={chosen}
                    opening={opening}
                    onEdit={() => void edit(chosen)}
                    onFinish={ahead === null ? close : () => setPicked(null)}
                  />
                )
              )}
              <DayPicker ahead={ahead} onPick={showDay} onView={setView} />
              {ahead !== null && (
                <Agenda
                  day={addDays(today(), ahead)}
                  stuck={ahead === 0 && data ? data.stuck : []}
                  selected={chosen?.id}
                  onSelect={setPicked}
                  onOpen={(block) => void edit(block)}
                  onEdit={setEditing}
                  onHours={() => setView("settings")}
                />
              )}
            </>
          )}
          <div ref={measure} className="shrink-0">
            <Composer
              label={turn?.answer?.asking ? "Jawab" : "Tulis tugas"}
              busy={waiting}
              size="small"
              opensWith={open}
              onSend={sendText}
              onVoice={sendVoice}
            />
          </div>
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

type PanelProps = { title: string; onClose: () => void; children: ReactNode };

function Panel({ title, onClose, children }: PanelProps) {
  return (
    <Frame shape="login">
      <section aria-label={title} className="flex h-full flex-col">
        <header className="flex shrink-0 items-center justify-between pt-3 pr-3 pl-5">
          <h1 className="text-base font-medium">{title}</h1>
          <button type="button" className="quiet" aria-label="Tutup" onClick={onClose}>
            <CloseIcon />
          </button>
        </header>
        {children}
      </section>
    </Frame>
  );
}

function Preferences() {
  const { data, error } = useResource(settingsData);

  return (
    <>
      {error && <Failure message={error} onRetry={settingsData.refresh} />}
      {data && <SettingsSections settings={data} />}
      {!data && !error && <Skeleton label="Memuat pengaturan" />}
    </>
  );
}

type CurrentProps = { block: Block; opening: boolean; onEdit: () => void; onFinish: () => void };

function Current({ block, opening, onEdit, onFinish }: CurrentProps) {
  return (
    <div className="flex items-center gap-2">
      <h1 className="min-w-0 grow">
        <button
          type="button"
          className="group block min-h-11 w-full rounded-xl px-1.5 text-left -outline-offset-2 hover:bg-surface active:opacity-70"
          title={block.title}
          aria-busy={opening}
          onClick={onEdit}
        >
          <span className="block truncate text-base leading-snug font-medium">{block.title}</span>
          <span
            className={`tabular flex items-center gap-1.5 text-[13px] ${block.late ? "text-warning" : "text-ink-2"}`}
          >
            {block.late && <LateIcon />}
            {timeRange(block.starts_at, block.ends_at)}
            <span className={`${EDIT_HINT} ml-1.5 group-hover:decoration-current`}>{opening ? "Membuka" : "Ubah"}</span>
          </span>
        </button>
      </h1>
      <BlockActions key={block.id} block={block} compact onFinish={onFinish} />
    </div>
  );
}

type DayPickerProps = {
  ahead: number | null;
  onPick: (ahead: number | null) => void;
  onView: (view: View) => void;
};

function DayPicker({ ahead, onPick, onView }: DayPickerProps) {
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
      {!shown && (
        <div className="flex items-center">
          <button type="button" className="quiet px-2.5" onClick={() => onView("routines")}>
            Rutinitas
          </button>
          <button type="button" className="quiet px-2.5" onClick={() => onView("settings")}>
            Atur
          </button>
        </div>
      )}
      {shown && (
        <div role="group" aria-label="Pilih hari" className="flex items-center">
          <button
            type="button"
            className="quiet px-0"
            aria-label="Hari sebelumnya"
            onClick={() => onPick(ahead - 1)}
          >
            <BackIcon />
          </button>
          <button
            type="button"
            className="quiet tabular w-24 px-0 text-ink"
            title="Kembali ke hari ini"
            aria-live="polite"
            onClick={() => onPick(0)}
          >
            {dayName(addDays(today(), ahead))}
          </button>
          <button
            type="button"
            className="quiet rotate-180 px-0"
            aria-label="Hari berikutnya"
            onClick={() => onPick(ahead + 1)}
          >
            <BackIcon />
          </button>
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

function Notice({ text, failed }: { text: string; failed: boolean }) {
  return (
    <span role="status" className={`flex min-w-0 items-center gap-2 ${failed ? "text-danger" : ""}`}>
      {failed && <LateIcon />}
      <span className="line-clamp-2 leading-snug" title={text}>
        {text}
      </span>
    </span>
  );
}

type SummaryProps = { block: Block | null | undefined; active: boolean; late: boolean; failed: boolean };

function Summary({ block, active, late, failed }: SummaryProps) {
  const notice = useNotice();

  if (notice || (failed && !block)) {
    return <Notice text={notice?.text ?? "Tidak tersambung"} failed={notice?.failed ?? true} />;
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
