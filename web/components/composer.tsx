"use client";

import { type KeyboardEvent, useEffect, useId, useRef, useState } from "react";
import { MAX_SECONDS, useRecorder } from "@/lib/recorder";
import { stopSpeaking, unlockVoice, useSpeaking } from "@/lib/voice";
import { CloseIcon, MicIcon, SendIcon, WaveIcon } from "./icons";
import { Waveform } from "./waveform";

const SIZES = { large: "size-18 [&>svg]:size-8", medium: "size-12", small: "size-11 min-h-11" };

type Props = {
  label: string;
  busy: boolean;
  size?: keyof typeof SIZES;
  opensWith?: "text" | "voice";
  onSend: (text: string) => void;
  onVoice: (audio: Blob) => void;
};

function clock(seconds: number) {
  return `${Math.floor(seconds / 60)}:${String(seconds % 60).padStart(2, "0")}`;
}

export function Composer({ label, busy, size = "medium", opensWith, onSend, onVoice }: Props) {
  const id = useId();
  const field = useRef<HTMLTextAreaElement>(null);
  const [text, setText] = useState("");
  const { recording, seconds, levels, problem, start, stop, cancel } = useRecorder(onVoice);
  const speaking = useSpeaking();
  const written = text.trim().length > 0;
  const round = `primary shrink-0 ${SIZES[size]}`;

  useEffect(() => {
    if (opensWith === "voice") void start();
    if (opensWith === "text") field.current?.focus();
  }, [opensWith, start]);

  function send() {
    if (busy || !written) return;
    unlockVoice();
    onSend(text.trim());
    setText("");
  }

  function record() {
    stopSpeaking();
    unlockVoice();
    void start();
  }

  function onKeyDown(event: KeyboardEvent) {
    if (event.key === "Enter" && !event.shiftKey && !event.nativeEvent.isComposing) {
      event.preventDefault();
      send();
    }
  }

  if (recording) {
    return (
      <div role="group" aria-label="Merekam" className="flex items-center gap-2">
        <button type="button" className="quiet shrink-0" aria-label="Batal rekam" onClick={cancel}>
          <CloseIcon />
        </button>
        <Waveform levels={levels} />
        <span className="tabular shrink-0 px-1.5 text-[13px] text-ink-2" aria-label={`Maksimal ${clock(MAX_SECONDS)}`}>
          {clock(seconds)}
        </span>
        <button type="button" className={`${round} recording`} aria-label="Kirim rekaman" onClick={stop}>
          <SendIcon />
        </button>
      </div>
    );
  }

  return (
    <form
      onSubmit={(event) => {
        event.preventDefault();
        send();
      }}
    >
      {problem && (
        <p role="alert" className="mb-2 text-[13px] text-danger">
          {problem}
        </p>
      )}
      <div className={`flex gap-2.5 ${size === "small" ? "items-end" : "items-center"}`}>
        <label htmlFor={id} className="sr-only">
          {label}
        </label>
        <textarea
          ref={field}
          id={id}
          rows={1}
          data-autofocus
          maxLength={2000}
          value={text}
          placeholder={busy ? "Memproses" : label}
          onChange={(event) => setText(event.target.value)}
          onKeyDown={onKeyDown}
          className={`field field-sizing-content resize-none placeholder:text-ink-2 ${
            size === "small" ? "max-h-[92px] min-h-11 py-[9px]" : "max-h-36 py-[11px]"
          } ${busy ? "waiting" : ""}`}
        />
        {written ? (
          <button type="submit" className={round} aria-label="Kirim" disabled={busy}>
            <SendIcon />
          </button>
        ) : speaking ? (
          <button type="button" className={round} aria-label="Hentikan suara" onClick={stopSpeaking}>
            <WaveIcon />
          </button>
        ) : (
          <button type="button" className={`${round} glow`} aria-label="Rekam suara" disabled={busy} onClick={record}>
            <MicIcon />
          </button>
        )}
      </div>
    </form>
  );
}
