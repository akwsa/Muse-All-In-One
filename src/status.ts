// Status akun tahap 2. Urutan pemeriksaan = urutan prioritas di DESAIN.md.

import type { Account, Snapshot } from "./api";
import type { Mood } from "./creature";

/** VPN diminta tetapi belum tersambung: kode inti menahan semua halaman akun. */
export const waitingForVpn = (snap: Snapshot) =>
  snap.route.kind === "vpn" && (snap.phase === "connecting" || snap.phase === "failed");

export type StatusKind = "sleeping" | "vpn-wait" | "failed" | "loading" | "sign-in" | "unopened" | "working" | "done" | "approval" | "stuck" | "ready";

export function statusOf(a: Account, vpnWaiting: boolean): { kind: StatusKind; text: string } {
  if (a.sleeping) return { kind: "sleeping", text: "Tidur" };
  if (vpnWaiting) return { kind: "vpn-wait", text: "Menunggu VPN" };
  if (a.pageState === "failed") return { kind: "failed", text: "Gagal dimuat" };
  if (a.pageState === "crashed") return { kind: "failed", text: "Halaman berhenti" };
  if (a.pageState === "loading") return { kind: "loading", text: "Memuat…" };
  if (a.sessionStatus === "may-need-sign-in") return { kind: "sign-in", text: "Mungkin perlu login" };
  if (a.pageState === null) return { kind: "unopened", text: "Belum dibuka" };
  // Status agen hanya perkiraan dari halaman, jadi tidak ditulis sebagai kepastian.
  if (a.agentStatus === "working") return { kind: "working", text: "Tampaknya bekerja" };
  if (a.agentStatus === "done") return { kind: "done", text: "Tampaknya selesai" };
  if (a.agentStatus === "waiting-approval") return { kind: "approval", text: "Tampaknya minta izin" };
  if (a.agentStatus === "stuck") return { kind: "stuck", text: "Mungkin macet" };
  return { kind: "ready", text: "Aktif" };
}

export const MOOD_OF: Record<StatusKind, Mood> = {
  sleeping: "sleeping",
  "vpn-wait": "waiting",
  failed: "failed",
  loading: "loading",
  "sign-in": "puzzled",
  unopened: "happy",
  working: "loading",
  done: "happy",
  approval: "puzzled",
  stuck: "sad",
  ready: "happy",
};
