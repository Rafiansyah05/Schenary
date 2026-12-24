"use client";

import { type ReactNode, useState } from "react";
import { messageOf } from "@/lib/api";
import { Sheet } from "./sheet";

type FormProps = {
  title: string;
  check?: () => string | null;
  save: () => Promise<void>;
  remove?: () => Promise<void>;
  confirmsRemoval?: boolean;
  onClose: () => void;
  children: ReactNode;
};

export function SheetForm({ title, check, save, remove, confirmsRemoval = false, onClose, children }: FormProps) {
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [confirming, setConfirming] = useState(false);

  async function run(action: () => Promise<void>) {
    setSaving(true);
    setError(null);
    try {
      await action();
      onClose();
    } catch (cause) {
      setError(messageOf(cause));
      setSaving(false);
    }
  }

  return (
    <Sheet title={title} onClose={onClose}>
      <form
        className="flex flex-col gap-5 overflow-y-auto px-5 pt-3 pb-[max(20px,env(safe-area-inset-bottom))]"
        onClick={() => setError(null)}
        onChange={() => setError(null)}
        onSubmit={(event) => {
          event.preventDefault();
          const problem = check?.() ?? null;
          setError(problem);
          if (!problem) void run(save);
        }}
      >
        {children}
        {error && (
          <p role="alert" className="text-danger">
            {error}
          </p>
        )}
        <div className="flex items-center justify-end gap-3">
          {remove && (
            <button
              type="button"
              className="quiet mr-auto -ml-3 text-danger hover:text-danger"
              disabled={saving}
              onClick={() => (confirmsRemoval && !confirming ? setConfirming(true) : void run(remove))}
            >
              {confirming ? "Yakin hapus?" : "Hapus"}
            </button>
          )}
          <button type="submit" className="primary px-6" disabled={saving}>
            {saving ? "Menyimpan" : "Simpan"}
          </button>
        </div>
      </form>
    </Sheet>
  );
}
