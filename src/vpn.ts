// Halaman VPN: saklar, status, alamat IP, profil, impor, dan uji kebocoran.

import * as api from "./api";
import type { VpnProfile } from "./api";
import { limited } from "./actions";
import { confirmAt, confirmKey, confirmation } from "./confirm";
import { creature } from "./creature";
import { openDialog, whenIdle } from "./dialogs";
import { el, icon } from "./dom";
import { openMenu } from "./menu";
import { attempt, focusOn, render, setView, ui } from "./ui";

let checking = false;
let repaint = () => {};
export const onVpnChanged = (paint: () => void) => (repaint = paint);

export type VpnState = "off" | "connecting" | "connected" | "failed";
export const vpnState = (): VpnState =>
  ui.snap.route.kind !== "vpn" ? "off" : ui.snap.phase === "off" ? "connecting" : ui.snap.phase;

export const VPN_WORDS: Record<VpnState, string> = {
  off: "mati",
  connecting: "menyambung",
  connected: "tersambung",
  failed: "gagal",
};

const selected = () => ui.snap.profiles.find((p) => p.id === ui.snap.selectedProfileId);

/** Tampilkan hasil aksi di halaman ini. */
function done(next: api.Snapshot, message: string): void {
  confirmAt("vpn", message);
  render(next);
}

// ---------- saklar ----------

export function disableVpn(): void {
  void openDialog({
    title: "Matikan VPN?",
    body: "Semua akun akan memakai alamat IP aslimu, dan situs bisa melihatnya.",
    confirm: "Matikan VPN",
    danger: true,
    run: async () => done(await api.setRoute({ kind: "direct" }), "VPN dimatikan. Situs sekarang melihat IP aslimu."),
  });
}

const enableVpn = () =>
  void attempt(
    async () => done(await api.setRoute({ kind: "vpn" }), "VPN dinyalakan."),
    "VPN tidak bisa dinyalakan.",
  );

export const retryVpn = () =>
  void attempt(async () => done(await api.retryRoute(), "Mencoba menyambung lagi."), "VPN tidak bisa dicoba lagi.");

// ---------- profil ----------

const encryptionWarning = "Komputer ini tidak bisa mengenkripsi, jadi rahasia VPN disimpan tanpa enkripsi.";

async function importFile(profile?: VpnProfile): Promise<void> {
  await attempt(async () => {
    const path = await api.pickConfFile();
    if (!path) return;
    const file = path.split(/[\\/]/).pop();
    whenIdle(() =>
      openDialog({
        title: profile ? `Impor ulang ${profile.name}?` : "Impor profil",
        body: `Berkas: ${file}`,
        extra: ui.snap.encryptionAvailable ? [] : [el("p", { className: "warn-box", textContent: encryptionWarning })],
        fields: profile ? [] : [{ name: "name", label: "Nama profil (boleh kosong: pakai nama berkas)", optional: true }],
        confirm: "Impor",
        run: async ({ name }) =>
          done(
            await api.importProfile(profile?.name ?? name, path, profile?.id ?? null),
            profile ? "Profil diimpor ulang dan dipilih." : "Profil diimpor dan dipilih.",
          ),
      }),
    );
  }, "Berkas tidak bisa dipilih.");
}

function pasteDialog(profile?: VpnProfile, name = ""): void {
  void openDialog({
    title: profile ? `Impor ulang ${profile.name}` : "Tempel isi .conf",
    body: "Isinya rahasia. Kotak ini dikosongkan setelah dikirim atau ditutup.",
    extra: ui.snap.encryptionAvailable ? [] : [el("p", { className: "warn-box", textContent: encryptionWarning })],
    fields: [
      ...(profile ? [] : [{ name: "name", label: "Nama profil (boleh kosong)", value: name, optional: true }]),
      { name: "text", label: "Seluruh isi berkas .conf", type: "textarea" as const, secret: true, maxLength: 65536 },
    ],
    confirm: "Impor",
    run: async (values) =>
      done(
        await api.importProfileText(profile?.name ?? values.name, values.text, profile?.id ?? null),
        profile ? "Profil diimpor ulang dan dipilih." : "Profil diimpor dan dipilih.",
      ),
  });
}

function renameDialog(profile: VpnProfile): void {
  void openDialog({
    title: "Ganti nama profil",
    body: "Awali dengan kode negara, misalnya \"SG - Kerja\", supaya zona waktu dan bahasa bisa mengikuti.",
    fields: [{ name: "name", label: "Nama profil", value: profile.name }],
    confirm: "Simpan",
    run: async ({ name }) => done(await api.renameProfile(profile.id, name), "Nama profil disimpan."),
  });
}

function deleteDialog(profile: VpnProfile): void {
  const on = vpnState() !== "off";
  const used = profile.id === ui.snap.selectedProfileId;
  const next = ui.snap.profiles.find((p) => p.id !== profile.id);
  const effect = !on || !used
    ? ""
    : next
      ? ` VPN akan menyambung ulang lewat ${next.name}.`
      : " Ini profil terakhir: halaman akun akan diblokir sampai kamu impor profil lain atau mematikan VPN.";
  void openDialog({
    title: `Hapus profil "${profile.name}"?`,
    body: `Untuk memakainya lagi, berkas .conf harus diimpor lagi.${effect}`,
    confirm: "Hapus",
    danger: true,
    run: async () => done(await api.deleteProfile(profile.id), `Profil "${profile.name}" dihapus.`),
  });
}

const select = (profile: VpnProfile) =>
  void attempt(
    async () => {
      done(await api.selectProfile(profile.id), `${profile.name} dipilih.`);
      focusOn(`profile-${profile.id}`);
    },
    "Profil tidak bisa dipilih.",
  );

// ---------- periksa dan uji ----------

async function checkIp(): Promise<void> {
  if (checking) return;
  checking = true;
  repaint();
  try {
    const next = await api.checkIp();
    checking = false;
    done(next, "Alamat IP sudah diperiksa ulang.");
  } catch (error) {
    checking = false;
    repaint();
    await attempt(() => Promise.reject(error), "IP tidak bisa diperiksa.");
  }
}

/** Halaman uji tampil di halaman akun, jadi halaman VPN ditutup dulu. */
function leakTest(): Promise<void> {
  return limited(
    async () => {
      await setView("accounts");
      render(await api.openLeakTest());
    },
    "Uji kebocoran tidak bisa dibuka.",
    () => void setView("vpn"),
  );
}

// ---------- halaman ----------

function button(label: string, focusKey: string, onclick: () => void, extra: Partial<HTMLButtonElement> = {}) {
  const node = el("button", { type: "button", className: "btn", textContent: label, onclick, ...extra });
  node.dataset.focus = focusKey;
  return node;
}

const section = (title: string | null, ...children: (Node | null)[]) =>
  el("article", { className: "project" }, title ? el("h3", { textContent: title }) : null, ...children);

const hint = (textContent: string) => el("p", { className: "hint", textContent });

function power(): HTMLElement {
  const { snap } = ui;
  const state = vpnState();
  const profile = selected();
  const title = {
    off: "VPN mati",
    connecting: "Menyambung…",
    connected: profile ? `Tersambung lewat ${profile.name}` : "Tersambung",
    failed: "Gagal tersambung",
  }[state];
  const detail = {
    off: snap.profiles.length ? "Situs melihat alamat IP aslimu." : "Impor profil dulu, baru VPN bisa dinyalakan.",
    connecting: snap.message ?? "Halaman akun ditahan sampai tersambung.",
    connected: "Berlaku untuk semua akun.",
    failed: `${snap.message ?? "VPN tidak menjawab."} Halaman akun diblokir.`,
  }[state];
  const on = state !== "off";
  const toggle = button("", "vpn-switch", () => (on ? disableVpn() : enableVpn()), {
    className: "switch",
    disabled: !on && !snap.profiles.length,
  });
  toggle.setAttribute("role", "switch");
  toggle.setAttribute("aria-checked", String(on));
  toggle.setAttribute("aria-label", "VPN");
  toggle.append(el("i"), el("span", { textContent: on ? "Nyala" : "Mati" }));

  return el(
    "article",
    { className: `project power power-${state}` },
    creature(5, "vpn", state === "connected" ? "happy" : state === "failed" ? "failed" : state === "off" ? "sleeping" : "waiting", "large"),
    el(
      "div",
      { className: "power-text" },
      el("h3", { textContent: title }),
      el("p", { textContent: detail }),
      state === "failed" ? button("Coba lagi", "vpn-retry", retryVpn, { className: "btn primary" }) : null,
    ),
    toggle,
  );
}

function addresses(): HTMLElement {
  const { snap } = ui;
  const state = vpnState();
  const seen =
    state === "connecting" || state === "failed" ? "Belum ada (halaman diblokir)" : (snap.publicIp ?? "Belum diketahui");
  const row = (label: string, value: string) =>
    el("div", { className: "fact" }, el("dt", { textContent: label }), el("dd", { textContent: value }));
  return section(
    "Alamat IP",
    el("dl", {}, row("Dilihat situs", seen), row("Asli komputer", snap.directIp ?? "Belum diketahui")),
    el(
      "div",
      { className: "project-actions" },
      button(checking ? "Memeriksa…" : "Periksa ulang", "vpn-check", () => void checkIp(), { ariaDisabled: String(checking) }),
      button("Uji kebocoran", "vpn-leak", () => void leakTest(), { disabled: !snap.accounts.length }),
    ),
    hint(
      snap.accounts.length
        ? "Uji kebocoran dibuka di akun yang sedang dipilih. Tekan Kembali di bilah atas untuk pulang."
        : "Tambah akun dulu untuk memakai uji kebocoran.",
    ),
  );
}

function profileRow(profile: VpnProfile): HTMLLIElement {
  const chosen = profile.id === ui.snap.selectedProfileId;
  const more = button("", `profile-${profile.id}`, () =>
    openMenu(`profile-${profile.id}`, [
      { label: "Ganti nama", run: () => renameDialog(profile) },
      { label: "Impor ulang dari berkas", run: () => void importFile(profile) },
      { label: "Impor ulang dengan tempel", run: () => pasteDialog(profile) },
      { label: "Hapus", danger: true, run: () => deleteDialog(profile) },
    ]),
    { className: "icon-btn", title: `Menu profil ${profile.name}`, ariaHasPopup: "menu" },
  );
  more.setAttribute("aria-label", `Menu profil ${profile.name}`);
  more.append(icon("dots"));
  return el(
    "li",
    { className: chosen ? "chat profile chosen" : "chat profile" },
    el(
      "div",
      { className: "chat-main" },
      el("span", { className: "chat-title", textContent: profile.name, title: profile.name }),
      el("span", { className: "hint address", textContent: `${profile.endpointHost}:${profile.endpointPort}` }),
      profile.needsReimport
        ? el(
            "div",
            { className: "warn-box" },
            el("span", { textContent: "Rahasia profil ini hilang atau rusak. Impor ulang berkas .conf." }),
            button("Pilih berkas", `refile-${profile.id}`, () => void importFile(profile)),
            button("Tempel teks", `retext-${profile.id}`, () => pasteDialog(profile)),
          )
        : null,
    ),
    chosen
      ? el("span", { className: "badge-chosen", textContent: "✓ Dipilih" })
      : profile.needsReimport
        ? null
        : button("Pakai", `use-${profile.id}`, () => select(profile), { title: `Pakai ${profile.name}` }),
    more,
  );
}

function profiles(): HTMLElement {
  const list = ui.snap.profiles;
  return section(
    "Profil",
    list.length
      ? el("ul", { className: "chats" }, ...list.map(profileRow))
      : hint("Belum ada profil. Ambil berkas .conf WireGuard dari penyedia VPN-mu, lalu impor di sini."),
    ui.snap.encryptionAvailable ? null : el("p", { className: "warn-box", textContent: encryptionWarning }),
    el(
      "div",
      { className: "project-actions" },
      button("Pilih berkas .conf", "vpn-file", () => void importFile(), {
        className: list.length ? "btn" : "btn primary",
      }),
      button("Tempel teks", "vpn-paste", () => pasteDialog()),
    ),
  );
}

export function vpnKey(): string {
  const { snap } = ui;
  return JSON.stringify([
    snap.profiles,
    snap.selectedProfileId,
    snap.route.kind,
    snap.phase,
    snap.message,
    snap.publicIp,
    snap.directIp,
    snap.encryptionAvailable,
    snap.accounts.length,
    checking,
    confirmKey(),
  ]);
}

export function vpnPage(): Node[] {
  return [
    el("div", { className: "view-head" }, el("h2", { textContent: "VPN" })),
    confirmation("vpn", "saved flash"),
    power(),
    addresses(),
    profiles(),
  ].filter((n): n is HTMLElement => !!n);
}

