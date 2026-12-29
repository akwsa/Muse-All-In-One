// Keadaan bersama antar bagian UI, pergantian halaman, dan pemberitahuan.

import type { Snapshot } from "./api";
import { forgetConfirmation } from "./confirm";
import { errorText, closeStaleDialog, setPageCovered } from "./dialogs";
import { byId, el } from "./dom";

export type View = "accounts" | "decisions" | "projects" | "vpn" | "settings" | "profile";

export const ui = {
  /** Diisi sebelum gambar pertama. */
  snap: null as unknown as Snapshot,
  view: "accounts" as View,
};

export const hooks = {
  /** Gambar ulang semua. */
  paint: () => {},
  /** Hanya lebar panel, tanpa menggambar ulang daftar. */
  layout: () => {},
  /** Lebarkan panel sempit sementara, atau kembalikan. */
  peek: (_open: boolean) => {},
};

export function render(next: Snapshot): void {
  ui.snap = next;
  hooks.paint();
  closeStaleDialog();
}

export function setView(view: View): Promise<void> {
  if (ui.view === view) return Promise.resolve();
  ui.view = view;
  forgetConfirmation();
  const covered = setPageCovered(view !== "accounts");
  hooks.paint();
  return covered;
}

export const findAccount = (id: string | null) => ui.snap.accounts.find((a) => a.id === id);

export async function attempt(action: () => Promise<unknown>, message: string): Promise<void> {
  try {
    await action();
  } catch (error) {
    showToast(message, errorText(error));
  }
}

// Pemberitahuan tampil di dalam panel daftar, bukan di atas halaman Muse.
let toastTimer: number | undefined;

export function showToast(message: string, detail?: string, action?: { label: string; run(): void }): void {
  // Saat terkunci tidak ada pemberitahuan, supaya nama akun tidak tertinggal.
  if (ui.snap?.locked) return;
  const toast = byId("toast");
  window.clearTimeout(toastTimer);
  const button = (textContent: string, onclick: () => void) =>
    el("button", { type: "button", className: "btn", textContent, onclick });
  toast.replaceChildren(
    el("p", { textContent: message }),
    ...(detail ? [el("p", { className: "toast-detail", textContent: detail })] : []),
    el(
      "div",
      { className: "actions" },
      action
        ? button(action.label, () => {
            hideToast();
            action.run();
          })
        : null,
      button("Tutup", hideToast),
    ),
  );
  toast.hidden = false;
  if (!detail) toastTimer = window.setTimeout(hideToast, action ? 10_000 : 6000);
  hooks.layout();
}

export function hideToast(): void {
  byId("toast").hidden = true;
  hooks.layout();
}

/** Tombol yang baru dipakai bisa hilang atau mati; fokus keyboard dipindahkan ke yang terdekat. */
export function focusOn(key: string, options?: FocusOptions): void {
  document.querySelector<HTMLElement>(`[data-focus="${CSS.escape(key)}"]`)?.focus(options);
}
