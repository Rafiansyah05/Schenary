import { useSyncExternalStore } from "react";
import { api } from "./api";
import { createStore } from "./store";
import type { Voice } from "./types";

const SILENCE = "data:audio/wav;base64,UklGRiQAAABXQVZFZm10IBAAAAABAAEAQB8AAEAfAAABAAgAZGF0YQAAAAA=";

const speaking = createStore(false);
let player: HTMLAudioElement | null = null;
let latest = 0;

function getPlayer() {
  player ??= new Audio();
  return player;
}

export function unlockVoice() {
  const audio = getPlayer();
  audio.src = SILENCE;
  audio.play().catch(() => {});
}

export function stopSpeaking() {
  latest += 1;
  player?.pause();
  window.speechSynthesis?.cancel();
  speaking.set(false);
}

function speakFromDevice(text: string, onEnd: () => void) {
  if (!("speechSynthesis" in window)) return onEnd();
  const utterance = new SpeechSynthesisUtterance(text);
  utterance.lang = "id-ID";
  utterance.onend = onEnd;
  utterance.onerror = onEnd;
  window.speechSynthesis.speak(utterance);
}

export async function speak(text: string, voice?: Voice) {
  stopSpeaking();
  const turn = latest;
  const finish = () => {
    if (turn === latest) speaking.set(false);
  };
  speaking.set(true);
  let address: string | undefined;
  try {
    address = URL.createObjectURL(await api.speech(text, voice));
    if (turn !== latest) return;
    const audio = getPlayer();
    audio.src = address;
    audio.onended = finish;
    await audio.play();
  } catch {
    if (turn === latest) speakFromDevice(text, finish);
  } finally {
    if (address) setTimeout(URL.revokeObjectURL, 60_000, address);
  }
}

export function useSpeaking() {
  return useSyncExternalStore(speaking.subscribe, speaking.get, () => false);
}
