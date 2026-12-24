import { useSyncExternalStore } from "react";
import { ApiError, api } from "./api";
import { createResource } from "./resource";

type PushState = "on" | "off" | "blocked" | "install" | "unsupported";

type InstallPrompt = Event & { prompt: () => Promise<unknown> };

const KEY = process.env.NEXT_PUBLIC_VAPID_PUBLIC_KEY ?? "";
const listeners = new Set<() => void>();
let installPrompt: InstallPrompt | null = null;

function setInstallPrompt(prompt: InstallPrompt | null) {
  installPrompt = prompt;
  listeners.forEach((listener) => listener());
}

if (typeof window !== "undefined") {
  window.addEventListener("beforeinstallprompt", (event) => {
    event.preventDefault();
    setInstallPrompt(event as InstallPrompt);
  });
  window.addEventListener("appinstalled", () => setInstallPrompt(null));
}

export function useInstallPrompt() {
  return useSyncExternalStore(
    (listener) => {
      listeners.add(listener);
      return () => {
        listeners.delete(listener);
      };
    },
    () => installPrompt,
    () => null,
  );
}

export async function install() {
  await installPrompt?.prompt();
  setInstallPrompt(null);
}

export function onWindows() {
  return navigator.userAgent.includes("Windows");
}

function needsHomeScreen() {
  const apple =
    /iPhone|iPad/.test(navigator.userAgent) ||
    (navigator.userAgent.includes("Macintosh") && navigator.maxTouchPoints > 1);
  return apple && !window.matchMedia("(display-mode: standalone)").matches;
}

async function subscription() {
  const registration = await navigator.serviceWorker.getRegistration();
  return registration?.pushManager.getSubscription();
}

async function pushState(): Promise<PushState> {
  if (needsHomeScreen()) return "install";
  if (!("serviceWorker" in navigator) || !("PushManager" in window)) return "unsupported";
  if (Notification.permission === "denied") return "blocked";
  return (await subscription()) ? "on" : "off";
}

export const pushData = createResource(pushState);

export async function startWorker() {
  if (!("serviceWorker" in navigator)) return;
  await navigator.serviceWorker.register("/sw.js", { scope: "/", updateViaCache: "none" });
  const current = await subscription();
  if (current) await api.subscribe(current.toJSON());
}

export async function enablePush() {
  if ((await Notification.requestPermission()) === "granted") {
    const registration = await navigator.serviceWorker.ready;
    let created: PushSubscription;
    try {
      created = await registration.pushManager.subscribe({
        userVisibleOnly: true,
        applicationServerKey: KEY,
      });
    } catch {
      await disablePush();
      throw new ApiError("Notifikasi gagal diaktifkan. Coba lagi.");
    }
    try {
      await api.subscribe(created.toJSON());
    } catch (error) {
      await created.unsubscribe();
      throw error;
    }
  }
  await pushData.refresh();
}

export async function disablePush() {
  if (!("serviceWorker" in navigator)) return;
  const current = await subscription();
  if (current) {
    await current.unsubscribe();
    await api.unsubscribe(current.endpoint);
  }
  await pushData.refresh();
}

export async function closeNotices(tag: string) {
  if (!("serviceWorker" in navigator)) return;
  const registration = await navigator.serviceWorker.getRegistration();
  const notices = await registration?.getNotifications({ tag });
  notices?.forEach((notice) => notice.close());
}
