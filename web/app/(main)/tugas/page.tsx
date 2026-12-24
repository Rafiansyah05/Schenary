import type { Metadata } from "next";
import { TasksScreen } from "@/components/tasks-screen";

export const metadata: Metadata = { title: "Tugas" };

export default function Page() {
  return <TasksScreen />;
}
