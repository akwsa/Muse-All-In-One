// Angka token mingguan. Hanya yang pernah dibaca dari halaman Usage; tidak menebak.

import type { Account } from "./api";

const number = new Intl.NumberFormat("id-ID", { maximumFractionDigits: 2 });
const STALE_AFTER = 7 * 86400;

export const USAGE_HINT = "Belum ada angka token. Buka Settings › Usage di halaman Muse akun ini sekali.";

export function ago(ts: number): string {
  const seconds = Math.max(0, Date.now() / 1000 - ts);
  if (seconds < 60) return "baru saja";
  if (seconds < 3600) return `${Math.floor(seconds / 60)} menit lalu`;
  if (seconds < 86400) return `${Math.floor(seconds / 3600)} jam lalu`;
  return `${Math.floor(seconds / 86400)} hari lalu`;
}

/** null kalau belum ada angka sama sekali. */
export function usageOf(a: Account): { short: string; full: string; mini: string; stale: boolean } | null {
  const left = a.weeklyUsedPct === null ? null : `${number.format(Math.max(0, 100 - a.weeklyUsedPct))}%`;
  const extra = a.additionalMillions ? `+${number.format(a.additionalMillions)} jt` : null;
  if (!left && !extra) return null;
  const stale = a.usageSeenAt !== null && Date.now() / 1000 - a.usageSeenAt > STALE_AFTER;
  const short = [left && `Token ${left}`, extra, stale && "angka lama"].filter(Boolean).join(" · ");
  const full = [
    left && `Sisa token mingguan ${left}`,
    extra && `token tambahan ${number.format(a.additionalMillions!)} juta`,
    a.usageSeenAt === null ? "waktu dibaca tidak diketahui" : `dibaca ${ago(a.usageSeenAt)}`,
    stale && "angka lama, jatah mingguan sudah berganti",
  ]
    .filter(Boolean)
    .join(", ");
  // Untuk panel ringkas: hanya angkanya.
  const mini = `${left ?? extra}${stale ? " lama" : ""}`;
  return { short, full, mini, stale };
}
