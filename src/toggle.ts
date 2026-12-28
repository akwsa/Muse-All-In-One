// Saklar berlabel untuk halaman Pengaturan.

import { el } from "./dom";

export function toggle(key: string, label: string, hint: string, on: boolean, change: (on: boolean) => void): HTMLButtonElement {
  const button = el(
    "button",
    { type: "button", className: "switch toggle", onclick: () => change(!on) },
    el("span", {}, el("b", { textContent: label }), el("small", { textContent: hint })),
    el("i"),
  );
  button.setAttribute("role", "switch");
  button.setAttribute("aria-checked", String(on));
  button.dataset.focus = key;
  return button;
}
