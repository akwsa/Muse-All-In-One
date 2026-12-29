// Backup profil: akun pilihan beserta login Muse. Berbeda dari Cadangan (security.ts):
// hanya menambah akun saat dibuka, dan berkasnya bisa dibuka juga di HP.

import * as api from "./api";
import type { Account, AccountsExport, AccountsFile } from "./api";
import { announce, confirmAt, confirmation } from "./confirm";
import { avatar, creature } from "./creature";
import { openDialog } from "./dialogs";
import { el, icon } from "./dom";
import { attempt, render, setView, ui } from "./ui";

/** Hasil simpan terakhir, tampil selama halaman ini terbuka. */
let report: AccountsExport | null = null;
let reports = 0;
export const dropProfileReport = () => void (report = null);

export const profileKey = () =>
  JSON.stringify([reports, !!report, ui.snap.accounts.length, confirmation()?.textContent ?? ""]);

const MIN = 10;

/** Daftar bercentang di dalam dialog. */
function picker(legend: string, rows: { art: HTMLElement; name: string; notes: [string, boolean][]; on: boolean }[]) {
  const boxes = rows.map((r) => el("input", { type: "checkbox", checked: r.on }));
  const node = el(
    "fieldset",
    { className: "choices" },
    el("legend", { textContent: legend }),
    ...rows.map((r, i) =>
      el(
        "label",
        { className: "choice" },
        boxes[i],
        r.art,
        el(
          "span",
          {},
          el("b", { textContent: r.name }),
          ...r.notes.map(([text, warn]) => el("small", { className: warn ? "" : "quiet", textContent: text })),
        ),
      ),
    ),
  );
  const picked = () => boxes.flatMap((box, i) => (box.checked ? [i] : []));
  return { node, boxes, picked };
}

// ---------- simpan ----------

export function saveProfileDialog(only?: string): void {
  const accounts = ui.snap.accounts;
  if (!accounts.length) return;
  const list = picker(
    "Akun yang disimpan",
    accounts.map((a: Account) => ({
      art: avatar(a, "happy", "small"),
      name: a.name,
      notes: [
        ...(a.email ? [[a.email, false] as [string, boolean]] : []),
        ...(a.sessionStatus === "active" ? [] : [["Mungkin belum login", true] as [string, boolean]]),
      ],
      on: a.id === only || accounts.length === 1,
    })),
  );
  const all = el("button", { type: "button", className: "btn" });
  const sync = () => (all.textContent = list.picked().length === accounts.length ? "Kosongkan centang" : "Pilih semua");
  all.onclick = () => {
    const on = list.picked().length !== accounts.length;
    for (const box of list.boxes) box.checked = on;
    // Tombol confirm diperiksa ulang lewat oninput milik dialog.
    all.dispatchEvent(new Event("input", { bubbles: true }));
  };
  list.node.addEventListener("input", sync);
  sync();

  void openDialog({
    title: "Simpan backup profil",
    extra: [
      list.node,
      ...(accounts.length > 1 ? [el("div", { className: "actions start" }, all)] : []),
      el(
        "div",
        { className: "warn-box stack" },
        el("b", { textContent: "Simpan berkas ini seperti kunci rumah." }),
        el("span", {
          textContent: "Siapa pun yang punya berkas dan password-nya bisa masuk ke akun Muse di dalamnya.",
        }),
        el("span", { textContent: "Password tidak bisa dipulihkan kalau lupa." }),
        el("span", { textContent: "Muse mungkin tetap meminta kode OTP di perangkat lain." }),
      ),
    ],
    fields: [
      { name: "password", label: `Password untuk berkas (paling sedikit ${MIN} huruf atau angka)`, type: "password" },
      { name: "again", label: "Ketik sekali lagi", type: "password" },
    ],
    check: (v) =>
      v.password.length < MIN
        ? `Password berkas paling sedikit ${MIN} huruf atau angka.`
        : v.password !== v.again
          ? "Dua password yang diketik tidak sama."
          : null,
    ready: () => list.picked().length > 0,
    confirm: "Pilih tempat simpan",
    busyLabel: "Menyimpan…",
    run: async ({ password }) => {
      const done = await api.exportAccounts(
        list.picked().map((i) => accounts[i].id),
        password,
      );
      // null: jendela simpan dibatalkan.
      if (!done) return;
      return () => {
        report = done;
        reports++;
        announce(`Backup profil tersimpan di ${done.path}`);
        render(ui.snap);
      };
    },
  });
}

// ---------- buka ----------

const LOGIN: Record<AccountsFile["accounts"][number]["login"], [string, boolean]> = {
  ok: ["Login masih berlaku", false],
  expired: ["Login sudah kedaluwarsa, nanti masuk lagi dengan email dan OTP", true],
  none: ["Tanpa login, nanti masuk dengan email dan OTP", true],
};

const day = new Intl.DateTimeFormat("id-ID", { dateStyle: "long", timeStyle: "short" });

function pickDialog(path: string, password: string, file: AccountsFile): void {
  const list = picker(
    "Akun yang ditambahkan",
    file.accounts.map((a) => ({
      art: creature(a.index % 10, a.name, a.login === "ok" ? "happy" : "puzzled", "small"),
      name: a.name,
      notes: [
        ...(a.email ? [[a.email, false] as [string, boolean]] : []),
        LOGIN[a.login],
        ...(a.exists ? [["Nama atau email ini sudah ada di komputer ini", true] as [string, boolean]] : []),
      ],
      on: !a.exists,
    })),
  );
  void openDialog({
    title: "Tambahkan akun dari berkas",
    body: `Berkas disimpan ${day.format(file.savedAt * 1000)}. Akun yang sudah ada di sini tidak diubah. Muse mungkin tetap meminta kode OTP di perangkat lain.`,
    extra: [
      list.node,
      ...(file.accounts.some((a) => a.exists)
        ? [
            el("p", {
              className: "hint",
              textContent:
                "Kalau itu memang akun yang sama dan ikut dicentang, jadinya dua akun dengan login yang sama: keluar di satu akun ikut mengeluarkan yang lain.",
            }),
          ]
        : []),
    ],
    ready: () => list.picked().length > 0,
    confirm: "Tambahkan",
    busyLabel: "Menambahkan…",
    run: async () => {
      const indexes = list.picked().map((i) => file.accounts[i].index);
      const next = await api.importAccounts(path, password, indexes);
      return () => {
        report = null;
        confirmAt("profile", `${indexes.length} akun ditambahkan. Akunnya masih tidur, ada di daftar kiri.`);
        render(next);
      };
    },
  });
}

async function startOpen(): Promise<void> {
  const path = await api.pickAccountsFile();
  // null: jendela pilih dibatalkan.
  if (path === null) return;
  await openDialog({
    title: "Buka backup profil",
    body: path,
    fields: [{ name: "password", label: "Password berkas", type: "password" }],
    confirm: "Lihat isinya",
    busyLabel: "Membuka…",
    run: async ({ password }) => {
      const file = await api.readAccountsFile(path, password);
      return () => pickDialog(path, password, file);
    },
  });
}

// ---------- tampilan ----------

function button(key: string, textContent: string, onclick: () => void, className = "btn", disabled = false) {
  const node = el("button", { type: "button", className, textContent, onclick, disabled });
  node.dataset.focus = key;
  return node;
}

export const openProfilePage = () => void setView("profile");

/** Kartu ringkas di Pengaturan. */
export const profileSection = () =>
  el(
    "article",
    { className: "project" },
    el("h3", { textContent: "Backup profil" }),
    el("p", {
      className: "hint",
      textContent: "Akun pilihan beserta login Muse, untuk dipindah ke komputer lain atau HP. Hanya menambah akun.",
    }),
    el("div", { className: "project-actions" }, button("profile-open", "Buka Backup profil", openProfilePage)),
  );

const DIFFERENCES: [string, string, string][] = [
  ["Isinya", "Akun yang kamu centang", "Seluruh isi aplikasi"],
  ["Login Muse", "Ikut", "Tidak ikut"],
  ["Saat dibuka", "Menambah akun", "Mengganti isi aplikasi"],
  ["Bisa dibuka di HP", "Bisa", "Tidak"],
];

function differences(): HTMLElement {
  const head = (textContent: string, scope: "col" | "row") => el("th", { textContent, scope });
  return el(
    "table",
    { className: "compare" },
    el(
      "thead",
      {},
      el("tr", {}, el("td"), head("Backup profil (halaman ini)", "col"), head("Cadangan (di Pengaturan)", "col")),
    ),
    el(
      "tbody",
      {},
      ...DIFFERENCES.map(([what, profile, backup]) => {
        const cells = [el("td", { textContent: profile }), el("td", { textContent: backup })];
        // Di jendela sempit judul kolom disembunyikan, jadi tiap sel membawa namanya sendiri.
        cells[0].dataset.label = "Backup profil";
        cells[1].dataset.label = "Cadangan";
        return el("tr", {}, head(what, "row"), ...cells);
      }),
    ),
  );
}

export function profilePage(): Node[] {
  const none = !ui.snap.accounts.length;
  const back = el(
    "button",
    { type: "button", className: "icon-btn", title: "Kembali ke Pengaturan", onclick: () => void setView("settings") },
    icon("back"),
  );
  back.setAttribute("aria-label", "Kembali ke Pengaturan");
  back.dataset.focus = "profile-back";
  return [
    el(
      "div",
      { className: "view-head settings-head" },
      el("div", { className: "who" }, back, el("h2", { textContent: "Backup profil" })),
      confirmation(),
    ),
    el(
      "article",
      { className: "project" },
      el("h3", { textContent: "Simpan akun ke berkas" }),
      el("p", {
        className: "hint",
        textContent:
          "Nama, email, warna, halaman terakhir, dan login Muse dari akun pilihanmu, dikunci dengan password. Login di berkas berlaku paling lama sekitar 29 hari.",
      }),
      el(
        "div",
        { className: "project-actions" },
        button("profile-save", "Pilih akun dan simpan", () => saveProfileDialog(), "btn primary", none),
      ),
      report
        ? el("p", { className: "saved", textContent: `✓ ${report.accounts} akun tersimpan di ${report.path}` })
        : null,
      report?.withoutLogin.length
        ? el("p", {
            className: "warn-box",
            textContent: `Tanpa login: ${report.withoutLogin.join(", ")}. Di perangkat lain akun ini harus masuk lagi dengan email dan OTP.`,
          })
        : null,
    ),
    el(
      "article",
      { className: "project" },
      el("h3", { textContent: "Buka berkas" }),
      el("p", { className: "hint", textContent: "Menambah akun dari berkas. Akun yang sudah ada tidak diubah." }),
      el(
        "div",
        { className: "project-actions" },
        button("profile-load", "Pilih berkas", () => void attempt(startOpen, "Berkas tidak bisa dibuka.")),
      ),
    ),
    el("article", { className: "project" }, el("h3", { textContent: "Bedanya dengan Cadangan" }), differences()),
  ];
}
