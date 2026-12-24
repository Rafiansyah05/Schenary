import { useCallback, useRef, useState } from "react";
import { ApiError, api, messageOf } from "./api";
import { setTaskStatus } from "./data";
import { refreshVisible } from "./resource";
import type { Answer, Choice, Stuck, Task } from "./types";
import { speak, stopSpeaking } from "./voice";

export type Turn = {
  id: number;
  text?: string;
  audio?: Blob;
  answer?: Answer;
  error?: string;
  replaces?: Pick<Answer, "created" | "created_routines">;
};

type Words = Pick<Turn, "text" | "audio" | "replaces">;

async function ask({ text, audio }: Words): Promise<Partial<Turn>> {
  if (text !== undefined) return { answer: await api.sendText(text, audio ? "voice" : "text") };
  if (!audio) return {};
  const { heard, ...answer } = await api.sendVoice(audio);
  return { answer, text: heard ?? undefined };
}

export function isWaiting(turn?: Turn) {
  return turn !== undefined && !turn.answer && !turn.error;
}

export function useTurns() {
  const [turns, setTurns] = useState<Turn[]>([]);
  const nextId = useRef(0);

  const update = useCallback((id: number, change: Partial<Turn>) => {
    setTurns((current) => current.map((turn) => (turn.id === id ? { ...turn, ...change } : turn)));
  }, []);

  const deliver = useCallback(
    async (id: number, words: Words) => {
      try {
        if (words.replaces) {
          await Promise.all([
            ...words.replaces.created.map(api.deleteTask),
            ...words.replaces.created_routines.map(api.deleteRoutine),
          ]);
          update(id, { replaces: undefined });
        }
        const result = await ask(words);
        update(id, result);
        if (result.answer?.mode === "voice") void speak(result.answer.reply);
      } catch (error) {
        const heard = error instanceof ApiError ? error.heard : undefined;
        update(id, { error: messageOf(error), ...(heard && { text: heard }) });
      }
      void refreshVisible();
    },
    [update],
  );

  const send = useCallback(
    (words: Words) => {
      const id = nextId.current++;
      setTurns((current) => [...current, { id, ...words }]);
      void deliver(id, words);
    },
    [deliver],
  );

  const sendText = useCallback((text: string) => send({ text }), [send]);
  const sendVoice = useCallback((audio: Blob) => send({ audio }), [send]);
  const clear = useCallback(() => {
    stopSpeaking();
    setTurns([]);
  }, []);

  function retry(turn: Turn) {
    update(turn.id, { error: undefined });
    void deliver(turn.id, turn);
  }

  function correct(turn: Turn, text: string) {
    const words = { text, audio: turn.audio, replaces: turn.answer ?? turn.replaces };
    update(turn.id, { ...words, answer: undefined, error: undefined });
    void deliver(turn.id, words);
  }

  function cancelTask(turn: Turn, answer: Answer, task: Task) {
    const tasks = answer.tasks.filter(({ id }) => id !== task.id);
    update(turn.id, { answer: { ...answer, tasks, reply: `${task.title} dibatalkan.` } });
    void setTaskStatus(task.id, "cancelled");
  }

  async function arrange(turn: Turn, answer: Answer, stuck: Stuck, choice: Choice) {
    try {
      const { reply, tasks } = await api.arrangeTask(stuck.task.id, choice);
      update(turn.id, {
        answer: {
          ...answer,
          reply,
          tasks: [...answer.tasks, ...tasks],
          stuck: answer.stuck.filter(({ task }) => task.id !== stuck.task.id),
        },
      });
    } catch (error) {
      update(turn.id, { answer: { ...answer, reply: messageOf(error), stuck: [] } });
    }
    void refreshVisible();
  }

  return { turns, sendText, sendVoice, clear, retry, correct, cancelTask, arrange };
}
