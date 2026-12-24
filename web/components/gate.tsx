"use client";

import dynamic from "next/dynamic";
import type { ReactNode } from "react";
import { useAccess } from "@/lib/access";

const Login = dynamic(() => import("./login").then((module) => module.Login));
const Shell = dynamic(() => import("./shell").then((module) => module.Shell));

export function Gate({ children }: { children: ReactNode }) {
  const access = useAccess();

  if (access === "checking") {
    return (
      <p role="status" className="sr-only">
        Memuat
      </p>
    );
  }
  return access === "in" ? <Shell>{children}</Shell> : <Login />;
}
