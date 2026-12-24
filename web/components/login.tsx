"use client";

import { type FormEvent, useEffect, useState } from "react";
import { prepareAuth, signIn, wrongPassword } from "@/lib/auth";
import logo from "@/public/logo/schenary.webp";
import { Logo } from "./logo";

export function Login() {
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    prepareAuth().catch(() => {});
  }, []);

  async function onSubmit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    const form = new FormData(event.currentTarget);
    setBusy(true);
    setError(null);
    try {
      await signIn(String(form.get("email")), String(form.get("password")));
    } catch (failure) {
      setError(
        wrongPassword(failure)
          ? "Email atau password salah."
          : "Belum bisa masuk. Periksa koneksi, lalu coba lagi.",
      );
      setBusy(false);
    }
  }

  return (
    <main className="mx-auto flex min-h-dvh w-full max-w-[400px] flex-col justify-center px-5 py-10">
      <h1 className="mb-10">
        <Logo image={logo} alt="Schenary" className="h-auto w-[200px]" fetchPriority="high" />
      </h1>
      <form onSubmit={onSubmit} className="flex flex-col gap-4">
        <label className="flex flex-col gap-1.5 text-[13px] text-ink-2">
          Email
          <input name="email" type="email" autoComplete="username" className="field" required />
        </label>
        <label className="flex flex-col gap-1.5 text-[13px] text-ink-2">
          Password
          <input name="password" type="password" autoComplete="current-password" className="field" required />
        </label>
        {error && (
          <p role="alert" className="text-danger">
            {error}
          </p>
        )}
        <button type="submit" className="primary mt-2 px-6" disabled={busy}>
          {busy ? "Memeriksa" : "Masuk"}
        </button>
      </form>
    </main>
  );
}
