// Mengizinkan satu kartu atas permintaan pengguna. Inti mengingatnya: yang sama tidak ditanya lagi.

import * as api from "./api";
import type { Account, PendingCard } from "./api";
import * as act from "./actions";
import { confirmAt } from "./confirm";
import { avatar } from "./creature";
import { errorText, openDialog, whenIdle } from "./dialogs";
import { el } from "./dom";
import { findAccount, render, showToast, ui } from "./ui";

export const REASONS: Record<PendingCard["reason"], string> = {
  payment: "Menyangkut uang. Jawab di halaman Muse; aplikasi tidak pernah menekannya.",
  sensitive: "Menyangkut sandi, kode, penghapusan, atau persetujuan syarat. Baca teksnya dulu sebelum mengizinkan.",
  network: "Peringatan: kalau diizinkan, Muse bisa menjangkau komputer lain di jaringan itu.",
  unclear:
    "Aplikasi tidak bisa memastikan kartu ini (tidak terbaca utuh, tombolnya tidak biasa, atau sudah ditekan tetapi belum hilang). Periksa di halaman Muse.",
};

export const REMEMBERED = "Permintaan yang sama tidak akan ditanya lagi.";

/** Kartu yang sedang ditekan, supaya tidak bisa ditekan dua kali. */
const pressing = new Set<string>();
const idOf = (card: PendingCard) => `${card.accountId}:${card.fingerprint}`;
export const isPressing = (card: PendingCard) => pressing.has(idOf(card));
export const pressingKey = () => [...pressing].join();

const current = (card: PendingCard) =>
  ui.snap.pendingAutoApprove.find((c) => c.accountId === card.accountId && c.fingerprint === card.fingerprint);

/** Akun yang masih boleh ditanyai: izin otomatis menyala, bangun, aplikasi tidak terkunci. */
function askable(accountId: string): Account | undefined {
  const account = findAccount(accountId);
  return !ui.snap.locked && account?.autoApprove.enabled && !account.sleeping ? account : undefined;
}

/** Teks dari halaman Muse: selalu teks biasa. */
export const cardText = (card: PendingCard) => el("div", { className: "card-text", textContent: card.text });

/** Melempar pesan siap tampil kalau gagal. */
async function press(card: PendingCard, name: string): Promise<void> {
  pressing.add(idOf(card));
  render(ui.snap);
  try {
    const next = await api.allowCard(card.accountId, card.fingerprint, card.text);
    pressing.delete(idOf(card));
    confirmAt("inbox", `Diizinkan di ${name}. ${REMEMBERED}`);
    render(next);
  } catch (error) {
    pressing.delete(idOf(card));
    render(ui.snap);
    throw error;
  }
}

/** Tombol di Kotak keputusan. */
export async function allow(card: PendingCard, name: string): Promise<boolean> {
  if (isPressing(card)) return false;
  try {
    await press(card, name);
    return true;
  } catch (error) {
    showToast("Kartu tidak diizinkan.", errorText(error));
    return false;
  }
}

const who = (account: Account) =>
  el("div", { className: "who" }, avatar(account, "puzzled", "small"), el("b", { textContent: account.name }));

function ask(card: PendingCard, account: Account, closed: () => void): void {
  const { reason, canAllow } = card;
  // "Buka akun" menghentikan pertanyaan berikutnya: pengguna pindah ke halaman Muse.
  let leaving = false;
  const stale = () => {
    const now = current(card);
    return !askable(card.accountId) || !now || now.text !== card.text || now.reason !== reason || now.canAllow !== canAllow;
  };
  void openDialog({
    title: "Izinkan kartu ini juga?",
    extra: [
      who(account),
      cardText(card),
      el("p", { className: "warn-box", textContent: REASONS[reason] }),
      ...(canAllow ? [el("p", { className: "hint", textContent: REMEMBERED })] : []),
    ],
    cancelLabel: "Nanti saja",
    confirm: canAllow ? "Izinkan" : "Buka akun",
    busyLabel: canAllow ? "Menekan…" : undefined,
    stale,
    closed: () => {
      if (!leaving) closed();
    },
    run: async () => {
      if (!canAllow) {
        leaving = true;
        return () => void act.wake(account);
      }
      try {
        await press(card, account.name);
      } catch (error) {
        if (!stale()) throw error;
        // Kartunya sudah tidak ada atau berubah: pertanyaannya ditutup, pesannya tetap tampil.
        showToast("Kartu tidak diizinkan.", errorText(error));
      }
    },
  });
}

function unreadable(account: Account): void {
  void openDialog({
    title: "Kartunya belum terbaca",
    extra: [who(account)],
    body: "Kartu izinnya harus dijawab di halaman Muse akun ini.",
    cancelLabel: "Nanti saja",
    confirm: "Buka akun",
    stale: () => {
      const a = askable(account.id);
      return !a || a.agentStatus !== "waiting-approval" || ui.snap.pendingAutoApprove.some((c) => c.accountId === a.id);
    },
    run: async () => () => void act.wake(account),
  });
}

/** Hanya penantian terbaru tiap akun yang berlaku. */
const turns = new Map<string, number>();

/**
 * Sesudah izin otomatis dinyalakan di akun yang menunggu izin. Kartu biasa langsung
 * ditekan inti; yang masih perlu keputusan ditanyakan satu per satu.
 * `since`: detik Unix saat tombol dinyalakan.
 */
export function askAfterEnable(accountId: string, since: number): void {
  const turn = (turns.get(accountId) ?? 0) + 1;
  turns.set(accountId, turn);
  const valid = () => turns.get(accountId) === turn && askable(accountId);
  const asked = new Set<string>();
  const unasked = () =>
    ui.snap.pendingAutoApprove.find((c) => c.accountId === accountId && !asked.has(c.fingerprint) && !isPressing(c));

  const pressed = () => ui.snap.autoApproveLog.some((e) => e.accountId === accountId && e.ts >= since);

  const next = () =>
    whenIdle(() => {
      const account = valid();
      const card = account && unasked();
      if (!card) return;
      asked.add(card.fingerprint);
      ask(card, account, next);
    });

  const deadline = Date.now() + 5000;
  const wait = () => {
    const account = valid();
    if (!account) return;
    if (unasked()) return next();
    if (Date.now() < deadline) return void window.setTimeout(wait, 200);
    // Sudah ditekan inti atau dijawab di halaman Muse: tidak ada yang perlu dikatakan.
    if (pressed() || account.agentStatus !== "waiting-approval") return;
    whenIdle(() => {
      if (!valid()) return;
      if (unasked()) next();
      else if (!pressed()) unreadable(account);
    });
  };
  wait();
}
