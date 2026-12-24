import type { ReactNode } from "react";
import { Gate } from "@/components/gate";

export default function MainLayout({ children }: { children: ReactNode }) {
  return <Gate>{children}</Gate>;
}
