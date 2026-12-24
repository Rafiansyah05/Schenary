import type { Metadata } from "next";
import { Island } from "@/components/island";

export const metadata: Metadata = { title: "Pulau" };

export default function IslandPage() {
  return <Island />;
}
