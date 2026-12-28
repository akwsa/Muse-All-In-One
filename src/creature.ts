// Karakter akun, digambar sendiri. Bentuk dan jambul diambil dari id akun, jadi
// tidak berubah saat aplikasi dibuka ulang, diganti nama, atau akun lain dihapus.

import type { Account } from "./api";

export type Mood = "happy" | "loading" | "waiting" | "failed" | "sleeping" | "puzzled" | "sad";

const BODIES = [
  // kotak membulat
  "M24 6C39 6 43 10 43 25S39 44 24 44 5 40 5 25 9 6 24 6z",
  // telur
  "M24 5C35 5 42 18 42 29S34 45 24 45 6 40 6 29 13 5 24 5z",
  // awan
  "M14 14C15 4 33 4 34 14C45 15 47 30 38 34C37 45 27 46 24 42C21 46 11 45 10 34C1 30 3 15 14 14z",
  // tetes
  "M24 6C32 6 44 24 44 33S36 44 24 44 4 42 4 33 16 6 24 6z",
  // si kaki gelombang
  "M7 25C7 1 41 1 41 25V42Q36.750 47 32.500 42T24 42 15.500 42 7 42z",
  // buncis lebar
  "M24 10C38 10 45 18 45 28S36 43 24 43 3 38 3 28 10 10 24 10z",
];

const TUFTS = [
  "",
  // antena
  '<path d="M24 11V4" class="stem"/><circle cx="24" cy="3.500" r="3" class="body"/>',
  // daun
  '<path d="M24 11q0-5 2-7" class="stem"/><path d="M26 4q8-4 9 1q-4 5-9-1z" class="body"/>',
];

function hash(value: string): number {
  let h = 2166136261;
  for (let i = 0; i < value.length; i++) h = Math.imul(h ^ value.charCodeAt(i), 16777619);
  return h >>> 0;
}

const eye = (x: number, dx: number, dy: number) =>
  `<ellipse cx="${x}" cy="23" rx="4.800" ry="5.600" class="white"/>` +
  `<circle cx="${x + dx}" cy="${23.500 + dy}" r="2.700" class="ink"/>` +
  `<circle cx="${x + dx + 0.900}" cy="${22.500 + dy}" r="0.900" class="white"/>`;
const eyes = (dx = 0, dy = 0) => eye(18, dx, dy) + eye(30, dx, dy);
const line = (d: string) => `<path d="${d}" class="line"/>`;

const FACES: Record<Mood, string> = {
  happy: eyes() + line("M19.500 32q4.500 4.500 9 0"),
  loading: eyes(0, -2) + '<circle cx="24" cy="33" r="2.200" class="ink"/>',
  waiting: eyes(2, 0) + line("M20.500 33h7"),
  failed: line("M14.500 19l6 4-6 4M33.500 19l-6 4 6 4") + line("M17 35q2.300-4 4.600 0t4.800 0t4.600 0"),
  sleeping: line("M14 23q4 4 8 0M26 23q4 4 8 0") + line("M21.500 33q2.500 2 5 0"),
  puzzled: eyes(0, 0) + line("M27 14.500l7-2.500") + '<circle cx="24" cy="33.500" r="2.500" class="ink"/>',
  sad: eyes(0, 2) + line("M20 35q4-4 8 0"),
};

/** Karakter lepas: colorIndex 0-9 memilih warna, seed memilih bentuk. */
export function creature(colorIndex: number, seed: string, mood: Mood, className = ""): HTMLSpanElement {
  const h = hash(seed);
  const body = BODIES[h % BODIES.length];
  const node = document.createElement("span");
  node.className = `creature color-${colorIndex % 10} ${className}`.trim();
  node.setAttribute("aria-hidden", "true");
  // Isinya hanya teks tetap di berkas ini; tidak ada data akun yang disisipkan.
  node.innerHTML =
    `<svg viewBox="0 0 48 48">${TUFTS[(h >>> 8) % TUFTS.length]}` +
    `<path d="${body}" class="fluff"/><path d="${body}" class="body"/><path d="${body}" fill="url(#shine)"/>` +
    `${FACES[mood]}</svg>`;
  return node;
}

function initials(name: string): string {
  const words = name.trim().split(/\s+/).slice(0, 2);
  // Angka dipakai sampai dua digit, supaya "Akun 1" dan "Akun 12" terbedakan.
  return words.map((w, i) => Array.from(w).slice(0, i > 0 && /^\d/.test(w) ? 2 : 1).join("")).join("").toUpperCase();
}

/** Karakter milik satu akun. Inisialnya hanya tampil saat panel sempit. */
export function avatar(account: Account, mood: Mood, className = ""): HTMLSpanElement {
  const node = creature(account.colorIndex, account.id, mood, className);
  const tag = document.createElement("span");
  tag.className = "tag";
  tag.textContent = initials(account.name);
  node.append(tag);
  return node;
}
