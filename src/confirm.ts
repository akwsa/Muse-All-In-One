// Konfirmasi singkat di dalam halaman aplikasi: terlihat di dekat aksinya,
// dibacakan sekali, dan hilang begitu ada aksi lain.

import { byId, el } from "./dom";

let mark: { at: string; text: string } | null = null;
/** Membuat aksi yang sama dua kali tetap terlihat baru. */
let count = 0;
let timer: number | undefined;

/** Dibacakan pembaca layar sekali; wadahnya tetap, tidak ikut digambar ulang. */
export function announce(text: string): void {
  window.clearTimeout(timer);
  const node = byId("announce");
  node.textContent = "";
  if (text) timer = window.setTimeout(() => (node.textContent = text), 100);
}

export const confirmKey = () => (mark ? `${count}|${mark.at}` : "");

/** Panggil sebelum menggambar ulang halaman. */
export function confirmAt(at: string, text: string): void {
  mark = { at, text };
  count++;
  announce(text);
}

/** Tanpa `at`: konfirmasi apa pun yang sedang berlaku, untuk halaman dengan satu tempat tanda. */
export function confirmation(at?: string, className = "saved"): HTMLElement | null {
  if (!mark || (at !== undefined && mark.at !== at)) return null;
  const node = el("p", { className, textContent: `✓ ${mark.text}` });
  node.dataset.confirm = "";
  return node;
}

/** Buang konfirmasi lama, tanpa menggambar ulang halaman. */
export function forgetConfirmation(): void {
  if (!mark) return;
  mark = null;
  announce("");
  for (const node of byId("view").querySelectorAll("[data-confirm]")) node.remove();
}

// Aksi lain di mana pun menghapus konfirmasi. Menutup pemberitahuan tidak dihitung.
document.addEventListener(
  "click",
  (event) => {
    const control = (event.target as Element).closest("button, select, a");
    if (control && !control.closest("#toast")) forgetConfirmation();
  },
  true,
);
