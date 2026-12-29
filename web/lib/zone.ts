import { useEffect } from "react";
import { api } from "./api";
import { refreshVisible } from "./resource";
import { deviceZone } from "./time";

const REPORTED_KEY = "schenary.zone";
const EVERY_MINUTE = 60_000;

async function reportZone() {
  const zone = deviceZone();
  if (localStorage.getItem(REPORTED_KEY) === zone) return;
  try {
    await api.saveZone(zone);
  } catch {
    return;
  }
  localStorage.setItem(REPORTED_KEY, zone);
  await refreshVisible();
}

export function useDeviceZone() {
  useEffect(() => {
    const report = () => void reportZone();
    report();
    document.addEventListener("visibilitychange", report);
    const timer = setInterval(report, EVERY_MINUTE);
    return () => {
      document.removeEventListener("visibilitychange", report);
      clearInterval(timer);
    };
  }, []);
}
