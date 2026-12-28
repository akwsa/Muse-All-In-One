// Hapus semua data: dipakai di Pengaturan dan di layar kunci.

import * as api from "./api";
import { openDialog } from "./dialogs";
import { el } from "./dom";
import { render, setView, showToast } from "./ui";

export const LOST = [
  "Semua akun di aplikasi ini beserta login dan datanya",
  "Folder, proyek, chat tersimpan, dan catatan",
  "Profil VPN beserta rahasianya",
  "Semua pengaturan, termasuk password kunci dan izin yang tersimpan",
];

export const lostList = () => el("ul", { className: "warn-list" }, ...LOST.map((textContent) => el("li", { textContent })));

const KEPT = "Akun Muse-nya sendiri tidak terhapus. Berkas cadangan yang sudah kamu simpan tetap ada.";

const WORD = "HAPUS";

export function confirmReset(onLock = false): void {
  void openDialog({
    title: onLock ? "Hapus semua data sekarang?" : "Hapus semua data?",
    body: `Ini tidak bisa dibatalkan. ${KEPT}`,
    extra: [lostList()],
    fields: [{ name: "word", label: `Ketik ${WORD} untuk melanjutkan` }],
    ready: ({ word }) => word.toUpperCase() === WORD,
    confirm: "Ya, hapus semua",
    busyLabel: "Menghapus…",
    danger: true,
    onLock,
    run: async () => {
      const next = await api.resetAppData();
      // Langsung di sini, bukan sesudah dialog tertutup: dari layar kunci, "state-changed"
      // membuka kunci dan menutup dialog sebelum jawaban perintah ini datang.
      render(next);
      void setView("accounts");
      showToast("Semua data sudah dihapus.");
    },
  });
}
