import "./app.css";
import { isTauri } from "@tauri-apps/api/core";
import * as api from "./api";
import * as act from "./actions";
import { avatar } from "./creature";
import { announce } from "./confirm";
import { decisionCount, decisionsKey, decisionsPage, showAccount } from "./decisions";
import { errorText } from "./dialogs";
import { byId, el, icon } from "./dom";
import { rememberShown, renderList, setupList } from "./list";
import { showLock } from "./lock";
import { closeMenu, menuInPanel } from "./menu";
import { askPermission } from "./permissions";
import { dropDraft } from "./privacy";
import { dropProfileReport, profileKey, profilePage } from "./profile";
import { dropBackupReport } from "./security";
import { noteNewSideChat, onProjectsChanged, projectsKey, projectsPage, trackingRibbon } from "./projects";
import { screenFor, SLOW_AFTER_MS, type ScreenActions } from "./screens";
import { onSettingsChanged, settingsKey, settingsPage } from "./settings";
import { MOOD_OF, statusOf, waitingForVpn } from "./status";
import { attempt, findAccount, hooks, render, setView, showToast, ui, type View } from "./ui";
import { disableVpn, onVpnChanged, retryVpn, VPN_WORDS, vpnKey, vpnPage, vpnState, type VpnState } from "./vpn";

const sample = import.meta.env.DEV && !isTauri();
const narrow = window.matchMedia("(max-width: 999px)");

/** Panel sempit yang dilebarkan sementara lewat ikon Akun. */
let peek = false;
let screenKey = "";
let viewKey = "";
const loadingSince = new Map<string, number>();

const app = byId("app");
const header = byId("header");
const page = byId("page");
const viewRoot = byId("view");
const toast = byId("toast");

// ---------- gambar ulang ----------

function paint(): void {
  if (showLock()) {
    // Tidak ada yang digambar di belakang layar kunci.
    dropDraft();
    dropBackupReport();
    dropProfileReport();
    viewKey = "";
    return;
  }
  trackLoading();
  renderLayout();
  renderList();
  rememberShown();
  renderRail();
  renderHeader();
  renderNotices();
  renderScreen();
  renderView();
}

function trackLoading(): void {
  for (const account of ui.snap.accounts) {
    if (account.pageState !== "loading") loadingSince.delete(account.id);
    else if (!loadingSince.has(account.id)) {
      loadingSince.set(account.id, Date.now());
      window.setTimeout(renderScreen, SLOW_AFTER_MS + 50);
    }
  }
}

function renderLayout(): void {
  const collapsed = narrow.matches || !ui.snap.sidebarOpen;
  // Menu dan pemberitahuan harus muat di panel, karena halaman Muse menutupi sisanya.
  const widened = peek || menuInPanel() || !toast.hidden || ui.snap.accounts.length === 0;
  const compact = collapsed && !widened;
  const changed = app.classList.contains("compact") !== compact;
  app.classList.toggle("compact", compact);
  byId("rail-accounts").setAttribute("aria-expanded", String(!compact));
  if (changed) renderList();
}

function renderRail(): void {
  for (const button of byId("rail").querySelectorAll<HTMLButtonElement>("button")) {
    // Backup profil bagian dari Pengaturan.
    if (button.dataset.view === (ui.view === "profile" ? "settings" : ui.view)) button.setAttribute("aria-current", "page");
    else button.removeAttribute("aria-current");
  }
  renderVpnMark();
  renderDecisionCount();
}

let shownDecisions: number | null = null;
function renderDecisionCount(): void {
  const count = decisionCount();
  if (count === shownDecisions) return;
  // Hanya keputusan baru yang dibacakan.
  if (shownDecisions !== null && count > shownDecisions) announce(`${count} keputusan menunggu.`);
  shownDecisions = count;
  const button = byId("rail").querySelector<HTMLButtonElement>('[data-view="decisions"]')!;
  const label = count ? `Kotak keputusan, ${count} menunggu` : "Kotak keputusan";
  button.title = label;
  button.setAttribute("aria-label", label);
  button.querySelector(".count-mark")?.remove();
  if (!count) return;
  const mark = el("span", { className: "count-mark", textContent: count > 99 ? "99+" : String(count) });
  mark.setAttribute("aria-hidden", "true");
  button.append(mark);
}

/** Penanda di ikon rel selama VPN dipakai: bentuknya berbeda, tidak hanya warnanya. */
let shownVpn: VpnState | null = null;
function renderVpnMark(): void {
  const state = vpnState();
  if (state === shownVpn) return;
  // Perubahan status (bukan keadaan awal) dibacakan sekali.
  if (shownVpn && state !== "off") announce(`VPN ${VPN_WORDS[state]}.`);
  shownVpn = state;
  const button = byId("rail").querySelector<HTMLButtonElement>('[data-view="vpn"]')!;
  const label = state === "off" ? "VPN" : `VPN, ${VPN_WORDS[state]}`;
  button.title = label;
  button.setAttribute("aria-label", label);
  button.querySelector(".vpn-mark")?.remove();
  if (state === "off") return;
  const mark = el("span", { className: `vpn-mark vpn-${state}`, textContent: { connected: "✓", connecting: "…", failed: "!" }[state] });
  mark.setAttribute("aria-hidden", "true");
  button.append(mark);
}

function renderHeader(): void {
  const account = findAccount(ui.snap.activeAccountId);
  header.className = account ? `color-${account.colorIndex % 10}` : "";
  if (!account) {
    header.replaceChildren();
    return;
  }
  const mood = MOOD_OF[statusOf(account, waitingForVpn(ui.snap)).kind];
  const blocked = account.sleeping || waitingForVpn(ui.snap);
  const key = JSON.stringify([account.id, account.name, blocked, mood, account.autoApprove.enabled, ui.snap.newChatTracking]);
  if (header.dataset.key === key && header.firstChild) return;
  header.dataset.key = key;
  const reload = el("button", {
    type: "button",
    className: "icon-btn",
    title: "Muat ulang",
    disabled: account.sleeping,
    onclick: () => void act.reload(account.id),
  });
  reload.setAttribute("aria-label", "Muat ulang halaman");
  reload.classList.add("reload");
  const back = el("button", {
    type: "button",
    className: "icon-btn",
    title: "Kembali",
    disabled: blocked,
    onclick: () => void attempt(() => api.navAction("back"), "Tidak bisa kembali."),
  });
  back.setAttribute("aria-label", "Kembali ke halaman sebelumnya");
  back.dataset.focus = "back";
  back.append(icon("back"));
  reload.dataset.focus = "reload";
  reload.append(icon("reload"));
  const ribbon = trackingRibbon("cancel-header");
  header.replaceChildren(
    back,
    el("div", { className: "pill" }, avatar(account, mood, "small"), el("span", { textContent: account.name })),
    ...(account.autoApprove.enabled ? [autoChip(account.id)] : []),
    ...(ribbon ? [ribbon] : []),
    reload,
  );
}

function autoChip(id: string): HTMLButtonElement {
  const chip = el(
    "button",
    { type: "button", className: "auto-chip", title: "Izin otomatis menyala. Klik untuk mengatur.", onclick: () => showAccount(id) },
    icon("bolt"),
    el("span", { textContent: "Izin otomatis" }),
  );
  chip.dataset.focus = "auto-chip";
  return chip;
}

function renderNotices(): void {
  const notes = [...ui.snap.warnings];
  if (ui.snap.startupErrorFile) {
    notes.push(`Data lama tidak bisa dibaca. Salinannya disimpan di ${ui.snap.startupErrorFile}`);
  }
  byId("notices").replaceChildren(...notes.map((n) => el("p", { className: "notice", textContent: n })));
}

const screenActions: ScreenActions = {
  add: () => act.addDialog(),
  open: (account) => void act.wake(account),
  retry: (account) =>
    void attempt(async () => render(await api.retryAccountPage(account.id)), "Halaman tidak bisa dimuat ulang."),
  retryVpn,
  disableVpn,
  openVpn: () => void setView("vpn"),
};

function renderScreen(): void {
  if (ui.snap.locked) return;
  const screen = screenFor(ui.snap, loadingSince.get(ui.snap.activeAccountId ?? ""), screenActions, sample);
  if (screen.key === screenKey) return;
  screenKey = screen.key;
  page.replaceChildren(...screen.build());
}

const PAGES = {
  decisions: { label: "Kotak keputusan", key: decisionsKey, build: decisionsPage },
  projects: { label: "Proyek", key: projectsKey, build: projectsPage },
  vpn: { label: "VPN", key: vpnKey, build: vpnPage },
  settings: { label: "Pengaturan", key: settingsKey, build: settingsPage },
  profile: { label: "Backup profil", key: profileKey, build: profilePage },
};

/** Halaman Keputusan, Proyek, VPN, dan Pengaturan menutupi area kanan. Area halaman tetap ada, supaya ukurannya tidak berubah. */
function renderView(): void {
  const open = ui.view !== "accounts";
  viewRoot.hidden = !open;
  header.inert = page.inert = open;
  if (ui.view !== "settings") {
    dropDraft();
    dropBackupReport();
  }
  if (ui.view !== "profile") dropProfileReport();
  if (ui.view === "accounts") {
    viewKey = "";
    return;
  }
  const shown = PAGES[ui.view];
  const key = `${ui.view}|${shown.key()}`;
  if (key === viewKey) return;
  const same = viewKey.split("|")[0] === ui.view;
  viewKey = key;
  viewRoot.setAttribute("aria-label", shown.label);
  const focused = (document.activeElement as HTMLElement | null)?.dataset.focus;
  const scroll = same ? viewRoot.scrollTop : 0;
  const restorePlace = same ? holdPlace() : null;
  viewRoot.replaceChildren(
    el("div", { className: "view-body" }, ...shown.build()),
  );
  viewRoot.scrollTop = scroll;
  restorePlace?.();
  if (focused) viewRoot.querySelector<HTMLElement>(`[data-focus="${CSS.escape(focused)}"]`)?.focus({ preventScroll: true });
}

// ---------- posisi baca ----------

/** Posisi penunjuk di halaman aplikasi, atau null kalau di luar. */
let pointerY: number | null = null;

/**
 * Isi di atas bisa bertambah atau hilang saat digambar ulang. Ingat isi yang
 * sedang dilihat (yang di bawah penunjuk didahulukan), lalu kembalikan ke
 * tempatnya, supaya tombol lain tidak bergeser ke bawah kursor.
 */
function holdPlace(): () => void {
  const view = viewRoot.getBoundingClientRect();
  const seen = [...viewRoot.querySelectorAll<HTMLElement>("[data-anchor]")]
    .map((node) => ({ key: node.dataset.anchor!, box: node.getBoundingClientRect() }))
    .filter(({ box }) => box.height && box.bottom > view.top && box.top < view.bottom);
  // Yang paling dalam di bawah penunjuk, lalu yang sesudahnya, lalu sisanya.
  let at = -1;
  if (pointerY !== null) seen.forEach(({ box }, i) => void (box.top <= pointerY! && pointerY! < box.bottom && (at = i)));
  const whole = seen.findIndex(({ box }) => box.top >= view.top);
  if (at < 0) at = Math.max(whole, 0);
  const order = [...seen.slice(at), ...seen.slice(0, at).reverse()];
  return () => {
    for (const { key, box } of order) {
      const node = viewRoot.querySelector<HTMLElement>(`[data-anchor="${CSS.escape(key)}"]`);
      if (!node?.getBoundingClientRect().height) continue;
      viewRoot.scrollTop += node.getBoundingClientRect().top - box.top;
      return;
    }
  };
}

// ---------- area halaman ----------

let boundsQueued = false;
function sendBounds(): void {
  if (boundsQueued) return;
  boundsQueued = true;
  requestAnimationFrame(() => {
    boundsQueued = false;
    const r = page.getBoundingClientRect();
    // Gagal sekali tidak apa-apa: perubahan ukuran berikutnya mengirim ulang.
    api.setViewBounds(r.x, r.y, r.width, r.height).catch(() => {});
  });
}

// ---------- mulai ----------

function railButton(view: View, label: string, name: Parameters<typeof icon>[0], onclick: () => void) {
  const button = el("button", { type: "button", className: "rail-btn", title: label, onclick });
  button.setAttribute("aria-label", label);
  button.dataset.view = view;
  button.dataset.focus = `rail-${view}`;
  button.append(icon(name));
  return button;
}

async function start(): Promise<void> {
  const accounts = railButton("accounts", "Akun", "account", () => {
    if (ui.view !== "accounts") return setView("accounts");
    if (narrow.matches) {
      peek = !peek;
      renderLayout();
    } else {
      void attempt(async () => render(await api.setSidebarOpen(!ui.snap.sidebarOpen)), "Panel tidak bisa diubah.");
    }
  });
  accounts.id = "rail-accounts";
  accounts.setAttribute("aria-controls", "panel");
  const vpn = railButton("vpn", "VPN", "shield", () => setView(ui.view === "vpn" ? "accounts" : "vpn"));
  const settings = railButton("settings", "Pengaturan", "settings", () =>
    setView(ui.view === "settings" ? "accounts" : "settings"),
  );
  settings.classList.add("bottom");
  byId("rail").append(
    accounts,
    railButton("decisions", "Kotak keputusan", "inbox", () => setView(ui.view === "decisions" ? "accounts" : "decisions")),
    railButton("projects", "Proyek", "projects", () => setView(ui.view === "projects" ? "accounts" : "projects")),
    vpn,
    settings,
  );
  setupList();

  hooks.paint = paint;
  hooks.layout = renderLayout;
  hooks.peek = (open) => {
    peek = open;
    renderLayout();
  };
  onProjectsChanged(renderView);
  onSettingsChanged(renderView);
  onVpnChanged(renderView);
  viewRoot.addEventListener("scroll", () => closeMenu());
  viewRoot.addEventListener("pointermove", (event) => (pointerY = event.clientY));
  viewRoot.addEventListener("pointerleave", () => (pointerY = null));

  const first = await api.getSnapshot();
  ui.snap = first;
  await Promise.all([
    api.on("state-changed", render),
    api.on("toast", (message) => showToast(message)),
    api.on("refit-bounds", sendBounds),
    api.on("new-side-chat", noteNewSideChat),
    api.on("media-permission-request", askPermission),
  ]);
  paint();

  narrow.addEventListener("change", () => {
    peek = false;
    closeMenu();
    renderLayout();
  });
  new ResizeObserver(sendBounds).observe(page);
  window.addEventListener("resize", sendBounds);
  sendBounds();
  // Umur angka token dan kartu terus bertambah.
  window.setInterval(() => {
    if (byId("menu").hidden) paint();
  }, 60_000);
}

start().catch((error) => {
  page.replaceChildren(
    el(
      "div",
      { className: "card" },
      el("h2", { textContent: "Aplikasi gagal dibuka" }),
      el("p", { textContent: "Tutup aplikasi, lalu buka lagi." }),
      el("code", { textContent: errorText(error) }),
    ),
  );
});
