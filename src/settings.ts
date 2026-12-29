// Halaman Pengaturan. Kunci, cadangan, dan hapus data ada di security.ts.

import * as api from "./api";
import type { AutoLockMinutes, Snapshot } from "./api";
import { confirmAt, confirmKey, confirmation, forgetConfirmation } from "./confirm";
import { el } from "./dom";
import { privacyKey, privacySections } from "./privacy";
import { profileSection } from "./profile";
import { backupSection, lockSection, resetSection, securityKey } from "./security";
import { toggle } from "./toggle";
import { attempt, focusOn, render, ui } from "./ui";

/** Angka yang sedang diketik, supaya tidak hilang saat halaman digambar ulang. */
let draft: string | null = null;
let repaint = () => {};
export const onSettingsChanged = (paint: () => void) => (repaint = paint);

export const settingsKey = () =>
  JSON.stringify([ui.snap.maxAwakeAccounts, ui.snap.accounts.map((a) => a.sleeping), ui.snap.activeAccountId, confirmKey(), privacyKey(), securityKey(), ui.snap.downloadDir, ui.snap.notificationsEnabled, ui.snap.zoom, ui.snap.closeToTray]);

/** Simpan satu pengaturan, lalu beri tanda di dekatnya. */
function save(at: string, message: string, action: () => Promise<Snapshot>, focus?: string): void {
  void attempt(async () => {
    const next = await action();
    confirmAt(at, message);
    render(next);
    if (focus) focusOn(focus);
  }, "Pengaturan tidak bisa disimpan.");
}

function windowSection(): HTMLElement {
  const { snap } = ui;
  const percent = Math.round(snap.zoom * 100);
  const sizes = [...new Set([50, 60, 70, 80, 90, 100, 110, 125, 150, percent])].sort((a, b) => a - b);
  const zoom = el(
    "select",
    {
      onchange: () =>
        save("zoom", `Ukuran halaman Muse ${zoom.value}%.`, () => api.setZoom(Number(zoom.value) / 100)),
    },
    ...sizes.map((n) => el("option", { value: String(n), textContent: `${n}%` })),
  );
  zoom.value = String(percent);
  zoom.dataset.focus = "zoom";
  return el(
    "article",
    { className: "project" },
    el("h3", { textContent: "Jendela dan pemberitahuan" }),
    el("label", { className: "setting" }, el("span", { textContent: "Ukuran halaman Muse (semua akun)" }), zoom),
    toggle("notify", "Pemberitahuan komputer", "Unduhan selesai, VPN putus atau tersambung lagi.", snap.notificationsEnabled, (on) =>
      save("notify", `Pemberitahuan komputer ${on ? "menyala" : "mati"}.`, () => api.setNotifications(on)),
    ),
    toggle("tray", "Tetap berjalan saat jendela ditutup", "Tombol tutup hanya menyembunyikan jendela.", snap.closeToTray, (on) =>
      save("tray", on ? "Aplikasi tetap berjalan saat jendela ditutup." : "Menutup jendela juga menutup aplikasi.", () =>
        api.setAppSettings(on, ui.snap.autoLockMinutes as AutoLockMinutes),
      ),
    ),
  );
}

function downloadSection(): HTMLElement {
  const dir = ui.snap.downloadDir;
  const pick = el("button", {
    type: "button",
    className: "btn",
    textContent: "Pilih folder",
    onclick: () =>
      void attempt(async () => {
        const path = await api.pickDownloadDir();
        if (path === null) return;
        const next = await api.setDownloadDir(path);
        confirmAt("download", "Folder unduhan diganti.");
        render(next);
      }, "Folder unduhan tidak bisa diganti."),
  });
  pick.dataset.focus = "download-pick";
  const reset = el("button", {
    type: "button",
    className: "btn",
    textContent: "Kembali ke bawaan",
    disabled: dir === null,
    onclick: () => save("download", "Kembali ke folder Unduhan bawaan.", () => api.setDownloadDir(null), "download-pick"),
  });
  reset.dataset.focus = "download-reset";
  return el(
    "article",
    { className: "project" },
    el("h3", { textContent: "Folder unduhan" }),
    el("p", { className: "path", textContent: dir ?? "Folder Unduhan bawaan komputer" }),
    el("div", { className: "project-actions" }, pick, reset),
  );
}

export function settingsPage(): Node[] {
  const { snap } = ui;
  const awake = snap.accounts.filter((a) => !a.sleeping).length;
  const others = snap.accounts.filter((a) => !a.sleeping && a.id !== snap.activeAccountId).length;

  const input = el("input", {
    type: "number",
    min: "1",
    max: "50",
    required: true,
    value: draft ?? String(snap.maxAwakeAccounts),
    oninput: () => {
      draft = input.value;
      forgetConfirmation();
    },
  });
  input.dataset.focus = "limit";
  const save = el("button", { type: "submit", className: "btn primary", textContent: "Simpan" });
  save.dataset.focus = "limit-save";
  const form = el(
    "form",
    {
      className: "limit",
      onsubmit: (event: SubmitEvent) => {
        event.preventDefault();
        forgetConfirmation();
        void attempt(async () => {
          const next = await api.setMaxAwakeAccounts(input.valueAsNumber);
          draft = null;
          confirmAt("limit", `Tersimpan: paling banyak ${next.maxAwakeAccounts} akun.`);
          render(next);
        }, "Batas tidak bisa disimpan.");
      },
    },
    el("label", {}, el("span", { textContent: "Paling banyak akun berjalan (1 sampai 50)" }), input),
    save,
  );

  const clean = el("button", {
    type: "button",
    className: "btn",
    textContent: "Tidurkan semua yang lain",
    disabled: !others,
    onclick: () =>
      void attempt(async () => {
        const done = await api.cleanUp();
        let report = `${done.sleptAccounts} akun ditidurkan.`;
        if (done.beforeMb !== null && done.afterMb !== null) {
          report += ` Memori: ${Math.round(done.beforeMb)} MB jadi ${Math.round(done.afterMb)} MB.`;
        }
        const next = await api.getSnapshot();
        confirmAt("clean", report);
        render(next);
        repaint();
      }, "Akun tidak bisa ditidurkan."),
  });
  clean.dataset.focus = "clean";

  return [
    // Tanda "tersimpan" punya tempat tetap di sini, supaya saklar dan pilihan tidak bergeser.
    el("div", { className: "view-head settings-head" }, el("h2", { textContent: "Pengaturan" }), confirmation()),
    el(
      "article",
      { className: "project" },
      el("h3", { textContent: "Akun berjalan" }),
      el("p", { className: "running", textContent: `${awake} dari ${snap.maxAwakeAccounts} akun berjalan` }),
      awake > snap.maxAwakeAccounts
        ? el("p", { className: "hint", textContent: "Akun yang disematkan, sedang bekerja, atau sedang dibuka tetap berjalan." })
        : null,
      el("p", { className: "hint", textContent: "Tiap akun berjalan memakai sekitar 360 MB RAM." }),
      form,
      el("p", { className: "hint", textContent: "Menurunkan batas bisa langsung menidurkan akun." }),
      el("div", { className: "project-actions" }, clean),
    ),
    windowSection(),
    downloadSection(),
    lockSection(),
    profileSection(),
    backupSection(),
    ...privacySections(),
    resetSection(),
  ];
}
