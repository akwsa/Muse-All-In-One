// Bagian Privasi di Pengaturan: zona waktu, bahasa, lokasi, dan izin tersimpan.

import * as api from "./api";
import type { Isolation, MediaPermission } from "./api";
import { confirmAt, forgetConfirmation } from "./confirm";
import { openDialog } from "./dialogs";
import { el } from "./dom";
import { attempt, findAccount, focusOn, render, setView, ui } from "./ui";

/** Pilihan yang belum diterapkan. */
let draft: Isolation | null = null;
export const dropDraft = () => void (draft = null);

const languageNames = new Intl.DisplayNames(["id"], { type: "language", languageDisplay: "standard" });
export const languageName = (code: string) => `${languageNames.of(code) ?? code}`;

export function timezoneName(zone: string): string {
  if (zone === "UTC") return "UTC";
  const offset = new Intl.DateTimeFormat("en-US", { timeZone: zone, timeZoneName: "shortOffset" })
    .formatToParts(new Date())
    .find((p) => p.type === "timeZoneName")?.value;
  return `${zone.split("/").pop()?.replace(/_/g, " ")} (${offset})`;
}

export const MEDIA_WORDS = { microphone: "Mikrofon", camera: "Kamera" } as const;

const LOCATION_WARNING = "Situs akan tahu lokasi aslimu, juga saat VPN menyala.";

const hint = (textContent: string) => el("p", { className: "hint", textContent });

function choose(focusKey: string, label: string, value: string, options: [string, string][]) {
  const select = el("select", {}, ...options.map(([v, textContent]) => el("option", { value: v, textContent })));
  select.value = value;
  select.dataset.focus = focusKey;
  return { select, row: el("label", {}, el("span", { textContent: label }), select) };
}

const MODES: [string, string][] = [
  ["auto", "Ikuti VPN"],
  ["custom", "Pilih sendiri"],
  ["system", "Asli komputer"],
];

function seen(): HTMLElement {
  const { effectiveIsolation: now } = ui.snap;
  const row = (label: string, value: string) =>
    el("div", { className: "fact" }, el("dt", { textContent: label }), el("dd", { textContent: value }));
  const place =
    now.geolocation === "system"
      ? "Lokasi asli dibagikan"
      : now.geolocation === "fake" && now.latitude !== null && now.longitude !== null
        ? `Disamarkan (${now.latitude.toFixed(2)}, ${now.longitude.toFixed(2)})`
        : "Diblokir";
  return el(
    "div",
    { className: "seen" },
    el("h4", { textContent: "Yang dilihat situs sekarang" }),
    el(
      "dl",
      {},
      row("Zona waktu", now.timezone ? timezoneName(now.timezone) : "Asli komputer"),
      row("Bahasa", now.language ? languageName(now.language) : "Asli komputer"),
      row("Lokasi", place),
      row("Sumber", now.source),
    ),
    now.sourceKind === "unknownPlace"
      ? el(
          "div",
          { className: "warn-box" },
          el("span", {
            textContent:
              'Lokasi profil VPN tidak dikenali, jadi situs melihat UTC. Pilih sendiri di bawah, atau ganti nama profilnya, misalnya "SG - Kerja".',
          }),
          el("button", { type: "button", className: "btn", textContent: "Buka halaman VPN", onclick: () => void setView("vpn") }),
        )
      : null,
  );
}

function save(next: Isolation): Promise<void> {
  const before = JSON.stringify(ui.snap.effectiveIsolation);
  return attempt(async () => {
    const snap = await api.setIsolation(next);
    draft = null;
    const reloaded = JSON.stringify(snap.effectiveIsolation) !== before;
    confirmAt("privacy", reloaded ? "Diterapkan. Halaman akun dimuat ulang." : "Diterapkan. Yang dilihat situs tidak berubah.");
    render(snap);
    focusOn("tz-mode");
  }, "Privasi tidak bisa disimpan.");
}

function form(): HTMLElement {
  const current = ui.snap.isolation;
  const value = draft ?? current;
  const zone = choose("tz-mode", "Zona waktu", value.timezoneMode, MODES);
  const zoneOwn = choose("tz", "Pilih zona waktu", value.customTimezone, api.TIMEZONES.map((z) => [z, timezoneName(z)]));
  const language = choose("lang-mode", "Bahasa", value.languageMode, MODES);
  const languageOwn = choose(
    "lang",
    "Pilih bahasa",
    value.customLanguage,
    api.LANGUAGES.map((l): [string, string] => [l, languageName(l)]).sort((a, b) => a[1].localeCompare(b[1], "id")),
  );
  const location = choose("geo", "Lokasi", value.geolocation, [
    ["block", "Blokir"],
    ["fake", "Samarkan ke kota VPN"],
    ["system", "Lokasi asli"],
  ]);
  const warning = el("p", { className: "warn-box", textContent: LOCATION_WARNING });
  const note = hint("Kalau kotanya tidak diketahui, lokasi tetap diblokir.");
  const apply = el("button", { type: "submit", className: "btn primary", textContent: "Terapkan" });
  apply.dataset.focus = "privacy-apply";

  const read = (): Isolation => ({
    ...current,
    timezoneMode: zone.select.value as Isolation["timezoneMode"],
    customTimezone: zoneOwn.select.value,
    languageMode: language.select.value as Isolation["languageMode"],
    customLanguage: languageOwn.select.value,
    geolocation: location.select.value as Isolation["geolocation"],
  });
  // Cukup ubah yang perlu, supaya pilihan tidak digambar ulang saat memakai keyboard.
  const sync = () => {
    zoneOwn.row.hidden = zone.select.value !== "custom";
    languageOwn.row.hidden = language.select.value !== "custom";
    warning.hidden = location.select.value !== "system";
    note.hidden = location.select.value !== "fake";
    apply.disabled = JSON.stringify(read()) === JSON.stringify(current);
  };
  const node = el(
    "form",
    {
      className: "privacy",
      onchange: () => {
        forgetConfirmation();
        draft = read();
        sync();
      },
      onsubmit: (event: SubmitEvent) => {
        event.preventDefault();
        const next = read();
        if (next.geolocation !== "system" || current.geolocation === "system") return void save(next);
        void openDialog({
          title: "Bagikan lokasi asli?",
          body: `${LOCATION_WARNING} Halaman akun dimuat ulang.`,
          confirm: "Bagikan",
          danger: true,
          run: async () => () => void save(next),
        });
      },
    },
    zone.row,
    zoneOwn.row,
    language.row,
    languageOwn.row,
    location.row,
    warning,
    note,
    hint("Menerapkan perubahan memuat ulang halaman akun. Teks yang belum terkirim hilang."),
    el("div", { className: "project-actions" }, apply),
  );
  sync();
  return node;
}

function revoke(permission: MediaPermission): void {
  void attempt(async () => {
    const next = await api.revokeMediaPermission(permission.accountId, permission.host, permission.kind);
    confirmAt("permission", "Izin dicabut. Halaman akunnya dimuat ulang.");
    render(next);
    const rest = document.querySelector<HTMLElement>('[data-focus^="revoke-"]');
    if (rest) rest.focus();
    else focusOn("tz-mode");
  }, "Izin tidak bisa dicabut.");
}

function permissions(): HTMLElement {
  const list = ui.snap.mediaPermissions;
  return el(
    "article",
    { className: "project" },
    el("h3", { textContent: "Izin mikrofon dan kamera" }),
    list.length
      ? el(
          "ul",
          { className: "chats" },
          ...list.map((p) => {
            const owner = findAccount(p.accountId)?.name ?? "Akun terhapus";
            const what = `${MEDIA_WORDS[p.kind]} · ${p.decision === "allow" ? "✓ Diizinkan" : "✕ Diblokir"}`;
            const button = el("button", { type: "button", className: "btn", textContent: "Cabut", onclick: () => revoke(p) });
            button.dataset.focus = `revoke-${p.accountId}-${p.kind}-${p.host}`;
            button.setAttribute("aria-label", `Cabut izin ${MEDIA_WORDS[p.kind]} untuk ${owner}`);
            return el(
              "li",
              { className: "chat" },
              el(
                "div",
                { className: "chat-main" },
                el("span", { className: "chat-title", textContent: owner }),
                el("span", { className: "hint", textContent: `${what} · ${p.host}` }),
              ),
              button,
            );
          }),
        )
      : hint("Belum ada izin tersimpan. Kalau halaman meminta mikrofon atau kamera, aplikasi bertanya dulu."),
  );
}

export const privacyKey = () =>
  JSON.stringify([ui.snap.isolation, ui.snap.effectiveIsolation, ui.snap.mediaPermissions, ui.snap.accounts.map((a) => a.name)]);

export function privacySections(): Node[] {
  return [el("article", { className: "project" }, el("h3", { textContent: "Privasi" }), seen(), form()), permissions()];
}
