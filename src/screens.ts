// Layar di area halaman. Saat akun siap, halaman muse.ai menutupi area ini.

import type { Account, Snapshot } from "./api";
import { avatar, creature, type Mood } from "./creature";
import { el, icon } from "./dom";

export const SLOW_AFTER_MS = 15_000;

export interface ScreenActions {
  add(): void;
  open(account: Account): void;
  retry(account: Account): void;
  retryVpn(): void;
  disableVpn(): void;
  openVpn(): void;
}

export interface Screen {
  /** Berubah hanya kalau isi layar berubah, supaya fokus tombol tidak hilang. */
  key: string;
  build(): Node[];
}

function button(label: string, onclick: () => void, primary = true) {
  return el("button", {
    type: "button",
    className: primary ? "btn primary" : "btn",
    textContent: label,
    onclick,
  });
}

const title = (text: string) => el("h2", { textContent: text });
const text = (value: string) => el("p", { textContent: value });
const actions = (...buttons: HTMLButtonElement[]) => el("div", { className: "actions" }, ...buttons);

function details(value: string | null) {
  if (!value) return null;
  return el("details", {}, el("summary", { textContent: "Lihat detail" }), el("code", { textContent: value }));
}

function dots() {
  return el("span", { className: "dots" }, el("i"), el("i"), el("i"));
}

/** Karakter besar, dengan penanda kecil di sudutnya kalau ada masalah. */
function hero(who: HTMLElement, mark?: "warning" | "shield" | "moon") {
  return el("span", { className: "hero" }, who, mark ? el("span", { className: `mark mark-${mark}` }, icon(mark)) : null);
}

/** Untuk layar tanpa akun tertentu, atau saat VPN menahan semua akun. */
function mascot(account: Account | undefined, mood: Mood) {
  return account ? avatar(account, mood, "large") : creature(9, "tamu", mood, "large");
}

function card(...children: (Node | null)[]): Node[] {
  return [el("div", { className: "card" }, ...children)];
}

export function screenFor(
  snap: Snapshot,
  loadingSince: number | undefined,
  act: ScreenActions,
  sample: boolean,
): Screen {
  const account = snap.accounts.find((a) => a.id === snap.activeAccountId);

  // Akun tidur didahulukan dari layar VPN: tidak ada halaman yang sedang ditahan.
  if (account?.sleeping) {
    return {
      key: `sleeping|${account.id}|${account.name}`,
      build: () =>
        card(
          hero(avatar(account, "sleeping", "large dim"), "moon"),
          title(`${account.name} sedang tidur`),
          text("Ssst, lagi istirahat. Login tetap tersimpan."),
          actions(button("Bangunkan", () => act.open(account))),
        ),
    };
  }
  // VPN didahulukan: selama belum tersambung, semua halaman akun diblokir.
  if (snap.route.kind === "vpn" && snap.phase === "connecting") {
    return {
      key: `vpn-connecting|${snap.message}`,
      build: () =>
        card(
          hero(mascot(account, "waiting"), "shield"),
          title("Menyambungkan VPN…"),
          dots(),
          text("Halaman akun ditahan sampai VPN tersambung, supaya alamat IP aslimu tidak terlihat."),
          snap.message ? text(snap.message) : null,
          actions(button("Buka halaman VPN", act.openVpn), button("Matikan VPN", act.disableVpn, false)),
        ),
    };
  }
  if (snap.route.kind === "vpn" && snap.phase === "failed") {
    return {
      key: `vpn-failed|${snap.message}`,
      build: () =>
        card(
          hero(mascot(account, "failed"), "shield"),
          title("VPN tidak tersambung, halaman diblokir"),
          text("Aplikasi tidak diam-diam memakai alamat IP aslimu."),
          actions(
            button("Coba lagi", act.retryVpn),
            button("Buka halaman VPN", act.openVpn, false),
            button("Matikan VPN", act.disableVpn, false),
          ),
          details(snap.message),
        ),
    };
  }

  if (!account) {
    return {
      key: "empty",
      build: () =>
        card(
          el(
            "span",
            { className: "crowd" },
            creature(4, "tamu-kiri", "happy"),
            creature(0, "tamu", "happy", "large"),
            creature(7, "tamu-kanan", "puzzled"),
          ),
          title("Belum ada akun"),
          text("Masih sepi di sini. Tambahkan akun, lalu login di halaman Muse. Aplikasi ini tidak meminta atau menyimpan password."),
          actions(button("Tambah akun", act.add)),
        ),
    };
  }

  const id = `${account.id}|${account.name}`;
  if (account.pageState === "failed" || account.pageState === "crashed") {
    const crashed = account.pageState === "crashed";
    return {
      key: `${account.pageState}|${id}|${account.pageError}`,
      build: () =>
        card(
          hero(avatar(account, "failed", "large"), "warning"),
          title(crashed ? "Halaman akun ini berhenti" : "Halaman Muse gagal dimuat"),
          text(`Akun: ${account.name}. Akun lain tidak terpengaruh.`),
          actions(button(crashed ? "Buka ulang" : "Coba lagi", () => act.retry(account))),
          details(account.pageError),
        ),
    };
  }
  if (account.pageState === "loading") {
    const slow = loadingSince !== undefined && Date.now() - loadingSince >= SLOW_AFTER_MS;
    return {
      key: `loading|${id}|${slow}`,
      build: () =>
        card(
          hero(avatar(account, "loading", "large")),
          title(`Membuka ${account.name}…`),
          dots(),
          slow ? text("Lebih lama dari biasanya.") : null,
          slow ? actions(button("Muat ulang", () => act.retry(account))) : null,
        ),
    };
  }
  if (account.pageState === null) {
    return {
      key: `unopened|${id}`,
      build: () =>
        card(
          hero(avatar(account, "happy", "large")),
          title(`${account.name} belum dibuka`),
          actions(button("Buka", () => act.open(account))),
        ),
    };
  }
  // Siap: area ini tertutup halaman muse.ai. Teks hanya terlihat di data contoh.
  return {
    key: `ready|${sample}`,
    build: () => (sample ? [el("p", { className: "sample-note", textContent: "Data contoh: halaman muse.ai tampil di sini." })] : []),
  };
}
