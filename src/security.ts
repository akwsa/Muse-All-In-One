// Pengaturan tahap 6: kunci aplikasi, cadangan, dan hapus semua data.

import * as api from "./api";
import type { AutoLockMinutes, BackupSummary, ExportReport } from "./api";
import { announce, confirmAt } from "./confirm";
import { openDialog, type Field } from "./dialogs";
import { el } from "./dom";
import { confirmReset } from "./reset";
import { attempt, focusOn, render, ui } from "./ui";

// ---------- kunci aplikasi ----------

const weak = (value: string) =>
  value && (value.length < 10 || /^\d+$/.test(value))
    ? "Password ini mudah ditebak. Lebih aman 10 huruf atau lebih, bukan angka saja."
    : null;

const twice = (label: string, advise?: Field["advise"]): Field[] => [
  { name: "password", label, type: "password", advise },
  { name: "again", label: "Ketik sekali lagi", type: "password" },
];

const checkNew = (min: number, what: string) => (values: Record<string, string>) =>
  values.password.length < min
    ? `${what} paling sedikit ${min} huruf atau angka.`
    : values.password !== values.again
      ? "Dua password yang diketik tidak sama."
      : null;

const CURRENT: Field = { name: "current", label: "Password kunci sekarang", type: "password" };

function passwordDialog(mode: "set" | "change" | "off"): void {
  const words = {
    set: ["Pasang password kunci", "Pasang", "Password kunci dipasang."],
    change: ["Ganti password kunci", "Ganti", "Password kunci diganti."],
    off: ["Matikan kunci aplikasi?", "Matikan kunci", "Kunci aplikasi dimatikan."],
  }[mode];
  void openDialog({
    title: words[0],
    body:
      mode === "off"
        ? "Siapa pun yang membuka aplikasi ini bisa memakai akunmu."
        : "Password ini hanya untuk aplikasi ini, bukan password Muse. Kalau lupa, tidak bisa dipulihkan: satu-satunya jalan adalah menghapus semua data.",
    fields: [...(mode === "set" ? [] : [CURRENT]), ...(mode === "off" ? [] : twice("Password kunci baru", weak))],
    confirm: words[1],
    danger: mode === "off",
    check: mode === "off" ? undefined : checkNew(6, "Password kunci"),
    run: async (values) => {
      const next = await api.setLockPassword(
        mode === "off" ? null : values.password,
        mode === "set" ? null : values.current,
      );
      return () => {
        confirmAt("lock", words[2]);
        render(next);
        focusOn(mode === "off" ? "lock-set" : "lock-change");
      };
    },
  });
}

const MINUTES: AutoLockMinutes[] = [0, 1, 5, 15, 30, 60];

function button(key: string, textContent: string, onclick: () => void, className = "btn", disabled = false) {
  const node = el("button", { type: "button", className, textContent, onclick, disabled });
  node.dataset.focus = key;
  return node;
}

export function lockSection(): HTMLElement {
  const { lockEnabled, autoLockMinutes } = ui.snap;
  const auto = el(
    "select",
    {
      disabled: !lockEnabled,
      onchange: () =>
        void attempt(async () => {
          const next = await api.setAppSettings(ui.snap.closeToTray, Number(auto.value) as AutoLockMinutes);
          confirmAt("lock", next.autoLockMinutes ? `Terkunci sendiri setelah ${next.autoLockMinutes} menit.` : "Kunci otomatis mati.");
          render(next);
        }, "Kunci otomatis tidak bisa disimpan."),
    },
    ...MINUTES.map((m) => el("option", { value: String(m), textContent: m ? `Setelah ${m} menit` : "Tidak pernah" })),
  );
  auto.value = String(autoLockMinutes);
  auto.dataset.focus = "lock-auto";
  return el(
    "article",
    { className: "project" },
    el("h3", { textContent: "Kunci aplikasi" }),
    el("p", {
      className: "hint",
      textContent: `${lockEnabled ? "Password kunci terpasang." : "Belum ada password kunci."} Kunci menahan orang yang membuka aplikasi ini; data di folder komputer tidak ikut terkunci.`,
    }),
    el(
      "div",
      { className: "project-actions" },
      ...(lockEnabled
        ? [
            button("lock-change", "Ganti password", () => passwordDialog("change")),
            button("lock-off", "Matikan kunci", () => passwordDialog("off")),
          ]
        : [button("lock-set", "Pasang password", () => passwordDialog("set"), "btn primary")]),
      button(
        "lock-now",
        "Kunci sekarang",
        () => void attempt(async () => render(await api.lockNow()), "Aplikasi tidak bisa dikunci."),
        "btn",
        !lockEnabled,
      ),
    ),
    el("label", { className: "setting" }, el("span", { textContent: "Kunci otomatis kalau tidak disentuh" }), auto),
  );
}

// ---------- cadangan ----------

/** Hasil cadangan terakhir, tampil selama halaman Pengaturan terbuka. */
let report: ExportReport | null = null;
let reports = 0;
export const dropBackupReport = () => void (report = null);

function exportDialog(): void {
  void openDialog({
    title: "Simpan cadangan",
    body: "Berisi nama akun, email, folder, proyek, catatan, profil VPN beserta rahasianya, dan pengaturan. Login Muse tidak ikut. Password cadangan tidak bisa dipulihkan.",
    fields: twice("Password untuk berkas cadangan"),
    check: checkNew(8, "Password cadangan"),
    confirm: "Pilih tempat simpan",
    busyLabel: "Menyimpan…",
    run: async ({ password }) => {
      const done = await api.exportBackup(password);
      // null: jendela simpan dibatalkan.
      if (!done) return;
      return () => {
        report = done;
        reports++;
        announce(`Cadangan tersimpan di ${done.path}`);
        render(ui.snap);
      };
    },
  });
}

function restoreDialog(path: string, password: string, found: BackupSummary): void {
  const gone = found.removedAccounts;
  void openDialog({
    title: "Pulihkan cadangan ini?",
    body: `Isi cadangan: ${found.accounts} akun, ${found.profiles} profil VPN, ${found.projects} proyek. Isi aplikasi sekarang diganti dengan isi ini.`,
    extra: [
      gone.length
        ? el(
            "div",
            { className: "warn-box" },
            el("b", { textContent: `${gone.length} akun akan dihapus beserta login dan datanya: ${gone.join(", ")}` }),
          )
        : el("p", { textContent: "Tidak ada akun yang dihapus." }),
      el("p", { textContent: "Login Muse tidak ikut di cadangan, jadi akun yang baru muncul harus login lagi." }),
    ],
    confirm: "Pulihkan",
    busyLabel: "Memulihkan…",
    danger: true,
    run: async () => {
      const next = await api.importBackup(path, password);
      return () => {
        report = null;
        confirmAt("backup", "Cadangan dipulihkan.");
        render(next);
      };
    },
  });
}

async function startRestore(): Promise<void> {
  const path = await api.pickBackupFile();
  // null: jendela pilih dibatalkan.
  if (path === null) return;
  await openDialog({
    title: "Buka cadangan",
    body: path,
    fields: [{ name: "password", label: "Password berkas cadangan", type: "password" }],
    confirm: "Periksa isinya",
    busyLabel: "Memeriksa…",
    run: async ({ password }) => {
      const found = await api.readBackup(path, password);
      return () => restoreDialog(path, password, found);
    },
  });
}

export function backupSection(): HTMLElement {
  return el(
    "article",
    { className: "project" },
    el("h3", { textContent: "Cadangan" }),
    el("p", { className: "hint", textContent: "Seluruh isi aplikasi, tanpa login Muse. Memulihkan mengganti isi aplikasi. Untuk memindah akun beserta login, pakai Backup profil." }),
    el(
      "div",
      { className: "project-actions" },
      button("backup-save", "Simpan cadangan", exportDialog),
      button("backup-load", "Pulihkan cadangan", () => void attempt(startRestore, "Cadangan tidak bisa dibuka.")),
    ),
    report ? el("p", { className: "saved", textContent: `✓ Cadangan tersimpan di ${report.path}` }) : null,
    report?.skippedSecrets
      ? el("p", {
          className: "warn-box",
          textContent: `${report.skippedSecrets} profil VPN rahasianya tidak ikut. Setelah dipulihkan, impor ulang berkas .conf untuk profil itu.`,
        })
      : null,
  );
}

export const resetSection = () =>
  el(
    "article",
    { className: "project danger-zone" },
    el("h3", { textContent: "Hapus semua data" }),
    el("p", { className: "hint", textContent: "Mengembalikan aplikasi seperti baru dipasang. Semua login di aplikasi ini hilang." }),
    el("div", { className: "project-actions" }, button("reset", "Hapus semua data", () => confirmReset(), "btn danger")),
  );

export const securityKey = () => JSON.stringify([ui.snap.lockEnabled, ui.snap.autoLockMinutes, reports, !!report]);
