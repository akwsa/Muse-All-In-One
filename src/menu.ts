// Satu menu kecil untuk akun, folder, proyek, dan chat.

import { byId, el } from "./dom";
import { hooks } from "./ui";

export interface MenuItem {
  label: string;
  run?(): void;
  /** Membuka daftar pilihan lanjutan di menu yang sama. */
  sub?(): MenuItem[];
  disabled?: boolean;
  danger?: boolean;
}

const menu = byId("menu");
/** data-focus tombol asal. */
let from: string | null = null;

const origin = () => (from ? document.querySelector<HTMLElement>(`[data-focus="${CSS.escape(from)}"]`) : null);

/** Menu dari panel daftar membuat panel sempit melebar, karena halaman Muse menutupi sisanya. */
export const menuInPanel = () => from !== null && byId("panel").contains(origin());

export function openMenu(focusKey: string, items: MenuItem[]): void {
  from = focusKey;
  hooks.layout();
  const anchor = origin();
  if (!anchor) return closeMenu();
  fill(items, anchor.getBoundingClientRect());
}

function fill(items: MenuItem[], anchor: DOMRect, back?: MenuItem[]): void {
  const list = back ? [{ label: "‹ Kembali", run: () => fill(back, anchor) }, ...items] : items;
  menu.replaceChildren(
    ...list.map((item, index) => {
      const node = el("button", {
        type: "button",
        textContent: item.sub ? `${item.label} ›` : item.label,
        disabled: !!item.disabled,
        className: item.danger ? "danger-text" : "",
        onclick: () => {
          if (item.sub) return fill(item.sub(), anchor, items);
          if (back && index === 0) return item.run?.();
          const target = origin();
          closeMenu();
          target?.focus();
          item.run?.();
        },
      });
      node.setAttribute("role", "menuitem");
      return node;
    }),
  );
  menu.hidden = false;
  menu.style.left = `${Math.max(4, Math.min(anchor.right - menu.offsetWidth, innerWidth - menu.offsetWidth - 8))}px`;
  menu.style.top = `${Math.max(8, Math.min(anchor.bottom - 4, innerHeight - menu.offsetHeight - 8))}px`;
  menu.querySelector<HTMLButtonElement>("button:not(:disabled)")?.focus();
}

export function closeMenu(returnFocus = false): void {
  if (from === null) return;
  const target = origin();
  menu.hidden = true;
  if (returnFocus) target?.focus();
  from = null;
  hooks.layout();
}

// Klik di dalam menu yang isinya sudah diganti tidak boleh dianggap klik di luar.
document.addEventListener("pointerdown", (event) => {
  if (!menu.contains(event.target as Node)) closeMenu();
});
menu.addEventListener("keydown", (event) => {
  if (event.key === "Escape") {
    event.preventDefault();
    return closeMenu(true);
  }
  if (event.key === "Tab") return closeMenu(true);
  if (event.key !== "ArrowDown" && event.key !== "ArrowUp") return;
  event.preventDefault();
  const items = [...menu.querySelectorAll<HTMLButtonElement>("button:not(:disabled)")];
  const step = event.key === "ArrowDown" ? 1 : items.length - 1;
  items[(items.indexOf(document.activeElement as HTMLButtonElement) + step) % items.length]?.focus();
});
// Klik di halaman Muse memindahkan fokus keluar dari UI.
window.addEventListener("blur", () => closeMenu());
