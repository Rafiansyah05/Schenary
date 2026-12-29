import { accessToken, signOut } from "./auth";
import type {
  Answer,
  Block,
  BlockAction,
  Choice,
  Mode,
  Routine,
  RoutineInput,
  Settings,
  SettingsInput,
  Task,
  TaskPatch,
  TaskStatus,
  Today,
  Usage,
  Voice,
  VoiceAnswer,
} from "./types";

const base = process.env.NEXT_PUBLIC_API_URL ?? "";
const TIMEOUT_MS = 40_000;

export const CLIENT_ID = Math.random().toString(36).slice(2);

export class ApiError extends Error {
  constructor(
    message: string,
    readonly heard?: string,
  ) {
    super(message);
  }
}

export async function open(path: string, init: RequestInit) {
  const token = await accessToken();
  return fetch(`${base}${path}`, {
    ...init,
    headers: {
      ...init.headers,
      Authorization: `Bearer ${token}`,
      "X-Client-Id": CLIENT_ID,
    },
  });
}

async function fetchOk(path: string, method: string, body?: unknown) {
  const plain = body === undefined || body instanceof FormData;
  let response: Response;
  try {
    response = await open(path, {
      method,
      headers: plain ? undefined : { "Content-Type": "application/json" },
      body: plain ? body : JSON.stringify(body),
      signal: AbortSignal.timeout(TIMEOUT_MS),
    });
  } catch {
    throw new ApiError("Tidak tersambung ke server. Coba lagi.");
  }
  if (response.status === 401) {
    await signOut();
  }
  if (!response.ok) {
    throw await problemOf(response);
  }
  return response;
}

async function request<T>(path: string, method = "GET", body?: unknown): Promise<T> {
  const response = await fetchOk(path, method, body);
  return response.status === 204 ? (undefined as T) : ((await response.json()) as T);
}

async function problemOf(response: Response) {
  const body: unknown = await response.json().catch(() => null);
  if (body && typeof body === "object" && "error" in body && typeof body.error === "string") {
    return new ApiError(body.error, "heard" in body && typeof body.heard === "string" ? body.heard : undefined);
  }
  return new ApiError("Server sedang bermasalah. Coba lagi.");
}

export function messageOf(error: unknown) {
  return error instanceof ApiError ? error.message : "Terjadi kesalahan. Coba lagi.";
}

export const api = {
  tasks: (status: TaskStatus) => request<Task[]>(`/v1/tasks?status=${status}`),
  updateTask: (id: string, patch: TaskPatch) => request<Answer>(`/v1/tasks/${id}`, "PATCH", patch),
  deleteTask: (id: string) => request<void>(`/v1/tasks/${id}`, "DELETE"),
  arrangeTask: (id: string, choice: Choice) =>
    request<Answer>(`/v1/tasks/${id}/schedule`, "POST", { choice }),
  repeatTask: (id: string, routine: RoutineInput) => request<Answer>(`/v1/tasks/${id}/routine`, "POST", routine),
  keepOne: (id: string, patch: TaskPatch) => request<Answer>(`/v1/tasks/${id}/routine`, "DELETE", patch),
  routines: () => request<Routine[]>("/v1/routines"),
  createRoutine: (routine: RoutineInput) => request<Answer>("/v1/routines", "POST", routine),
  updateRoutine: (id: string, routine: RoutineInput) => request<Answer>(`/v1/routines/${id}`, "PUT", routine),
  deleteRoutine: (id: string) => request<void>(`/v1/routines/${id}`, "DELETE"),
  today: () => request<Today>("/v1/today"),
  schedule: (from: string, to: string) => request<Block[]>(`/v1/schedule?from=${from}&to=${to}`),
  actOnBlock: (id: string, action: BlockAction) => request<Answer>(`/v1/blocks/${id}/${action}`, "POST"),
  settings: () => request<Settings>("/v1/settings"),
  saveSettings: (settings: SettingsInput) => request<Answer>("/v1/settings", "PUT", settings),
  saveZone: (timezone: string) => request<void>("/v1/timezone", "PUT", { timezone }),
  usage: () => request<Usage>("/v1/usage"),
  subscribe: (subscription: PushSubscriptionJSON) =>
    request<void>("/v1/push/subscriptions", "POST", subscription),
  unsubscribe: (endpoint: string) => request<void>("/v1/push/subscriptions", "DELETE", { endpoint }),
  sendText: (text: string, source: Mode) => request<Answer>("/v1/messages/text", "POST", { text, source }),
  sendVoice: (audio: Blob) => {
    const form = new FormData();
    form.append("audio", audio, "vn");
    return request<VoiceAnswer>("/v1/messages/voice", "POST", form);
  },
  speech: async (text: string, voice?: Voice) =>
    (await fetchOk("/v1/tts", "POST", { text, voice })).blob(),
};
