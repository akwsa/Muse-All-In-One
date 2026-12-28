// Layar kunci. Selama terkunci hanya ini (dan dialog "Lupa password?") yang bisa dijangkau.

import * as api from "./api";
import { announce, forgetConfirmation } from "./confirm";
import { creature } from "./creature";
import { errorText, openDialog, peekable, setLocked } from "./dialogs";
import { byId, el } from "./dom";
import { closeMenu } from "./menu";
import { confirmReset, lostList } from "./reset";
import { hideToast, render, ui } from "./ui";

let shown = false;

function forgot(): void {
  void openDialog({
    title: "Lupa password?",
    body: "Password kunci tidak bisa dipulihkan. Satu-satunya jalan adalah menghapus semua data aplikasi ini:",
    extra: [lostList()],
    confirm: "Lanjut hapus data",
    danger: true,
    onLock: true,
    run: async () => () => confirmReset(true),
  });
}

function build(): HTMLElement {
  const input = el("input", { type: "password", id: "unlock", maxLength: 128, required: true });
  input.setAttribute("autocomplete", "off");
  const failure = el("p", { className: "failure" });
  failure.setAttribute("role", "alert");
  const open = el("button", { type: "submit", className: "btn primary", textContent: "Buka kunci" });
  let busy = false;
  const form = el(
    "form",
    {
      onsubmit: async (event: SubmitEvent) => {
        event.preventDefault();
        if (busy) return;
        busy = true;
        const password = input.value;
        input.value = "";
        failure.textContent = "";
        open.textContent = "Memeriksa…";
        try {
          render(await api.unlockApp(password));
        } catch (error) {
          failure.textContent = errorText(error);
          input.focus();
        }
        open.textContent = "Buka kunci";
        busy = false;
      },
    },
    el("div", { className: "field" }, el("label", { htmlFor: "unlock", textContent: "Password kunci" }), peekable(input)),
    failure,
    open,
  );
  return el(
    "div",
    { className: "card" },
    creature(7, "kunci", "sleeping", "large"),
    el("h2", { textContent: "Aplikasi terkunci" }),
    el("p", { textContent: "Masukkan password kunci aplikasi (bukan password Muse)." }),
    form,
    el("button", { type: "button", className: "link", textContent: "Lupa password?", onclick: forgot }),
  );
}

/** Tampilkan atau lepas layar kunci sesuai keadaan. true kalau sedang terkunci. */
export function showLock(): boolean {
  const locked = ui.snap.locked;
  if (locked === shown) return locked;
  shown = locked;
  const screen = byId("lock");
  const app = byId("app");
  if (locked) {
    closeMenu();
    hideToast();
    byId("toast").replaceChildren();
    forgetConfirmation();
    announce("");
  }
  setLocked(locked);
  document.body.classList.toggle("locked", locked);
  app.inert = locked;
  screen.hidden = !locked;
  screen.replaceChildren(...(locked ? [build()] : []));
  if (locked) screen.querySelector("input")!.focus();
  else window.setTimeout(() => byId("rail-accounts").focus());
  return locked;
}
