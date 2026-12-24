import type { Metadata } from "next";
import { ScheduleScreen } from "@/components/schedule-screen";

export const metadata: Metadata = { title: "Jadwal" };

export default function Page() {
  return <ScheduleScreen />;
}
