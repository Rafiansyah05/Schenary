import { useCallback, useEffect, useRef, useState } from "react";

export const MAX_SECONDS = 60;
export const LEVELS = 24;

const TICK_MS = 100;
const SHORTEST_MS = 500;
const FORMATS = ["audio/webm;codecs=opus", "audio/mp4"];
const QUIET = Array.from({ length: LEVELS }, () => 0);

type Session = { stop: () => void; cancel: () => void };

let active = 0;

export function isRecording() {
  return active > 0;
}

function problemOf(error: unknown) {
  const name = error instanceof DOMException ? error.name : "";
  if (name === "NotAllowedError") return "Mikrofon belum diizinkan. Izinkan di pengaturan browser.";
  if (name === "NotFoundError") return "Mikrofon tidak ditemukan.";
  return "Mikrofon tidak bisa dipakai. Coba lagi.";
}

function meter(stream: MediaStream) {
  const context = new AudioContext();
  const analyser = context.createAnalyser();
  analyser.fftSize = 8192;
  context.createMediaStreamSource(stream).connect(analyser);
  const samples = new Uint8Array(analyser.fftSize);
  return {
    read() {
      analyser.getByteTimeDomainData(samples);
      const loudest = samples.reduce((peak, sample) => Math.max(peak, Math.abs(sample - 128)), 0);
      return Math.min(1, loudest / 64);
    },
    close: () => void context.close(),
  };
}

function begin(stream: MediaStream, onLevel: (level: number, ms: number) => void, onEnd: (audio: Blob | null) => void) {
  const mimeType = FORMATS.find((format) => MediaRecorder.isTypeSupported(format));
  const recorder = new MediaRecorder(stream, { mimeType, audioBitsPerSecond: 32_000 });
  const volume = meter(stream);
  const parts: Blob[] = [];
  const startedAt = Date.now();
  let keep = true;
  const timer = setInterval(() => {
    const elapsed = Date.now() - startedAt;
    onLevel(volume.read(), elapsed);
    if (elapsed >= MAX_SECONDS * 1000) stop();
  }, TICK_MS);

  function stop() {
    if (recorder.state !== "inactive") recorder.stop();
  }

  recorder.ondataavailable = ({ data }) => parts.push(data);
  recorder.onstop = () => {
    active -= 1;
    clearInterval(timer);
    volume.close();
    stream.getTracks().forEach((track) => track.stop());
    const long = Date.now() - startedAt >= SHORTEST_MS;
    onEnd(keep && long ? new Blob(parts, { type: recorder.mimeType }) : null);
  };
  recorder.start();
  active += 1;
  return {
    stop,
    cancel() {
      keep = false;
      stop();
    },
  };
}

export function useRecorder(onRecorded: (audio: Blob) => void) {
  const session = useRef<Session | null>(null);
  const opening = useRef(false);
  const gone = useRef(false);
  const [recording, setRecording] = useState(false);
  const [seconds, setSeconds] = useState(0);
  const [levels, setLevels] = useState(QUIET);
  const [problem, setProblem] = useState<string | null>(null);

  useEffect(() => {
    gone.current = false;
    return () => {
      gone.current = true;
      session.current?.cancel();
    };
  }, []);

  const start = useCallback(async () => {
    if (session.current || opening.current) return;
    opening.current = true;
    setProblem(null);
    try {
      const stream = await navigator.mediaDevices.getUserMedia({ audio: true });
      if (gone.current) {
        stream.getTracks().forEach((track) => track.stop());
        return;
      }
      setLevels(QUIET);
      setSeconds(0);
      session.current = begin(
        stream,
        (level, elapsed) => {
          setLevels((before) => [...before.slice(1), level]);
          setSeconds(Math.floor(elapsed / 1000));
        },
        (audio) => {
          session.current = null;
          setRecording(false);
          if (audio) onRecorded(audio);
        },
      );
      setRecording(true);
    } catch (error) {
      setProblem(problemOf(error));
    } finally {
      opening.current = false;
    }
  }, [onRecorded]);

  return {
    recording,
    seconds,
    levels,
    problem,
    start,
    stop: () => session.current?.stop(),
    cancel: () => session.current?.cancel(),
  };
}
