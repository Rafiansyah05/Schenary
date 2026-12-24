import { createStore } from "./store";

type Access = "checking" | "in" | "out";
type Stored = { access_token: string; expires_at: number };

const url = process.env.NEXT_PUBLIC_SUPABASE_URL ?? "";
const key = process.env.NEXT_PUBLIC_SUPABASE_PUBLISHABLE_KEY ?? "";
const EXPIRY_MARGIN_MS = 90_000;

export const SESSION_KEY = "schenary.auth";
export const access = createStore<Access>("checking");

function stored(): Stored | null {
  try {
    const session: unknown = JSON.parse(localStorage.getItem(SESSION_KEY) ?? "null");
    if (!session || typeof session !== "object") return null;
    if (!("access_token" in session) || typeof session.access_token !== "string") return null;
    if (!("expires_at" in session) || typeof session.expires_at !== "number") return null;
    return { access_token: session.access_token, expires_at: session.expires_at };
  } catch {
    return null;
  }
}

export function checkAccess() {
  access.set(stored() ? "in" : "out");
}

async function connect() {
  const { AuthClient } = await import("@supabase/auth-js");
  const client = new AuthClient({
    url: `${url}/auth/v1`,
    headers: { apikey: key },
    storageKey: SESSION_KEY,
    detectSessionInUrl: false,
  });
  client.onAuthStateChange((event) => {
    if (event !== "INITIAL_SESSION") checkAccess();
  });
  return client;
}

let connecting: ReturnType<typeof connect> | undefined;

export function prepareAuth() {
  connecting ??= connect().catch((error: unknown) => {
    connecting = undefined;
    throw error;
  });
  return connecting;
}

export async function accessToken() {
  const session = stored();
  if (session && session.expires_at * 1000 - Date.now() > EXPIRY_MARGIN_MS) return session.access_token;
  const { data, error } = await (await prepareAuth()).getSession();
  if (error) throw error;
  return data.session?.access_token ?? "";
}

export async function signIn(email: string, password: string) {
  const { error } = await (await prepareAuth()).signInWithPassword({ email, password });
  if (error) throw error;
}

export async function signOut() {
  await (await prepareAuth()).signOut({ scope: "local" });
}

export function wrongPassword(error: unknown) {
  return error instanceof Error && "code" in error && error.code === "invalid_credentials";
}
