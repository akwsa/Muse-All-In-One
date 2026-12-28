// Kotak keputusan, dan per akun: token, izin otomatis, yang diingat, riwayat.

import * as api from "./api";
import type { Account, AllowedCard, ApproveLogEntry, CardCategory, PendingCard } from "./api";
import * as act from "./actions";
import { allow, askAfterEnable, cardText, isPressing, pressingKey, REASONS, REMEMBERED } from "./allow";
import { confirmAt, confirmKey, confirmation } from "./confirm";
import { avatar, creature } from "./creature";
import { openDialog } from "./dialogs";
import { el, icon } from "./dom";
import { waitingForVpn } from "./status";
import { attempt, findAccount, focusOn, render, setView, ui } from "./ui";
import { ago, USAGE_HINT, usageOf } from "./usage";

/** Bagian rincian yang sedang terbuka, supaya tidak menutup saat digambar ulang. */
const opened = new Set<string>();

const CATEGORIES: Record<CardCategory, string> = {
  "open-site": "buka situs",
  download: "unduh",
  "send-email": "kirim email",
  "send-message": "kirim pesan",
  post: "posting",
  upload: "unggah",
  connector: "sambungan layanan",
  device: "akses perangkat",
};

/** Akun yang menunggu izin tetapi kartunya tidak terbaca di sini. */
const waitingOnly = () =>
  ui.snap.accounts.filter(
    (a) =>
      !a.sleeping &&
      !waitingForVpn(ui.snap) &&
      a.agentStatus === "waiting-approval" &&
      !ui.snap.pendingAutoApprove.some((c) => c.accountId === a.id),
  );

export const decisionCount = () => ui.snap.pendingAutoApprove.length + waitingOnly().length;

function button(label: string, focusKey: string, onclick: () => void, className = "btn") {
  const node = el("button", { type: "button", className, textContent: label, onclick });
  node.dataset.focus = focusKey;
  return node;
}

const hint = (textContent: string) => el("p", { className: "hint", textContent });

const who = (account: Account) =>
  el("div", { className: "who" }, avatar(account, "happy", "small"), el("b", { textContent: account.name }));

/** Buka halaman ini tepat di kartu akunnya. */
export function showAccount(id: string): void {
  void setView("decisions");
  focusOn(`switch-${id}`);
}

// ---------- aksi ----------

function done(next: api.Snapshot, at: string, message: string): void {
  confirmAt(at, message);
  render(next);
}

function toggle(account: Account): void {
  const on = !account.autoApprove.enabled;
  const key = `auto-${account.id}`;
  const waiting = account.agentStatus === "waiting-approval";
  const since = Math.floor(Date.now() / 1000);
  const run = async (acknowledged: boolean) => {
    done(
      await api.setAutoApprove(account.id, on, acknowledged),
      key,
      `Izin otomatis ${on ? "dinyalakan" : "dimatikan"} untuk ${account.name}.`,
    );
    if (on && (waiting || findAccount(account.id)?.agentStatus === "waiting-approval")) askAfterEnable(account.id, since);
  };
  if (!on || account.autoApprove.warned) {
    return void attempt(() => run(false), "Izin otomatis tidak bisa diubah.");
  }
  void openDialog({
    title: `Nyalakan izin otomatis di ${account.name}?`,
    art: creature(2, "hati-hati", "puzzled", "large"),
    body: "Selama menyala, semua kartu izin di akun ini langsung diizinkan tanpa bertanya, termasuk kirim email dan pesan, posting, dan unggah.",
    extra: [
      el(
        "ul",
        { className: "warn-list" },
        el("li", {
          textContent:
            "Yang tetap ditanyakan: uang; sandi, kode, hapus, dan syarat; sambungan ke jaringan atau komputer lain; dan kartu yang tidak terbaca.",
        }),
        el("li", { textContent: "Kartu sensitif atau jaringan yang sudah kamu izinkan tidak ditanyakan lagi." }),
        el("li", { textContent: "Bisa salah membaca kartu dan menekan yang tidak kamu maksud." }),
        el("li", { textContent: "Bisa melanggar aturan Muse." }),
      ),
    ],
    confirm: "Saya paham, nyalakan",
    danger: true,
    run: async () => {
      await run(true);
      return () => focusOn(`switch-${account.id}`);
    },
  });
}

function forget(account: Account, item: AllowedCard): void {
  void attempt(async () => {
    done(
      await api.forgetAllowedCard(account.id, item.id),
      `auto-${account.id}`,
      "Dihapus. Permintaan itu akan ditanya lagi.",
    );
    const rest = document.querySelector<HTMLElement>(`[data-focus^="forget-${CSS.escape(account.id)}-"]`);
    if (rest) rest.focus({ preventScroll: true });
    else focusOn(`switch-${account.id}`, { preventScroll: true });
  }, "Tidak bisa dihapus.");
}

function clearLog(account: Account): void {
  void openDialog({
    title: "Kosongkan riwayat?",
    body: `Riwayat izin akun ${account.name} dihapus dan tidak bisa dikembalikan.`,
    confirm: "Kosongkan",
    danger: true,
    run: async () => {
      done(await api.clearAutoApproveLog(account.id), `auto-${account.id}`, "Riwayat dikosongkan.");
      return () => focusOn(`switch-${account.id}`);
    },
  });
}

// ---------- kotak keputusan ----------

const openButton = (account: Account, key: string) => button("Buka akun", key, () => void act.wake(account));

function allowButton(card: PendingCard, account: Account): HTMLButtonElement {
  const busy = isPressing(card);
  const key = `allow-${card.accountId}-${card.fingerprint}`;
  const node = button(
    busy ? "Menekan…" : "Izinkan",
    key,
    // Jawabannya bisa baru datang 8 detik kemudian: halaman tidak boleh ikut meloncat.
    () => void allow(card, account.name).then((ok) => focusOn(ok ? "inbox" : key, { preventScroll: true })),
    "btn primary",
  );
  node.disabled = busy;
  return node;
}

function cardItem(card: PendingCard): HTMLLIElement | null {
  const account = findAccount(card.accountId);
  if (!account) return null;
  const tags = [...card.sites, card.category && CATEGORIES[card.category], `terlihat ${ago(card.firstSeen)}`];
  const item = el(
    "li",
    { className: `decision color-${account.colorIndex % 10}` },
    who(account),
    cardText(card),
    el("p", { className: "chat-meta" }, ...tags.filter(Boolean).map((t) => el("span", { className: "tag-chip", textContent: t! }))),
    el("p", { className: "warn-box", textContent: REASONS[card.reason] }),
    card.canAllow ? hint(REMEMBERED) : null,
    el(
      "div",
      { className: "project-actions" },
      card.canAllow ? allowButton(card, account) : null,
      openButton(account, `go-${card.accountId}-${card.fingerprint}`),
    ),
  );
  item.dataset.anchor = `card-${card.accountId}-${card.fingerprint}`;
  return item;
}

function inbox(): HTMLElement {
  const cards = ui.snap.pendingAutoApprove.map(cardItem).filter((n): n is HTMLLIElement => !!n);
  const others = waitingOnly().map((account) => {
    const item = el(
      "li",
      { className: `decision color-${account.colorIndex % 10}` },
      who(account),
      el("p", { className: "summary", textContent: "Tampaknya menunggu izin. Isi kartunya hanya bisa dilihat di halamannya." }),
      el("div", { className: "project-actions" }, openButton(account, `go-${account.id}`)),
    );
    item.dataset.anchor = `waiting-${account.id}`;
    return item;
  });
  const count = cards.length + others.length;
  const heading = el("h3", { textContent: count ? `Menunggu keputusanmu (${count})` : "Menunggu keputusanmu", tabIndex: -1 });
  heading.dataset.focus = "inbox";
  heading.dataset.anchor = "inbox";
  return el(
    "article",
    { className: "project" },
    heading,
    confirmation("inbox"),
    count
      ? hint("Menolak dilakukan di halaman Muse akunnya.")
      : el("div", { className: "empty" }, creature(4, "beres", "happy", "large"), hint("Tidak ada yang menunggu.")),
    count ? el("ul", { className: "chats" }, ...cards, ...others) : null,
  );
}

// ---------- per akun ----------

function fold(id: string, title: string, ...content: (Node | null)[]): HTMLDetailsElement {
  const summary = el("summary", { textContent: title });
  summary.dataset.focus = `fold-${id}`;
  const node = el("details", { open: opened.has(id) }, summary, ...content);
  node.ontoggle = () => void (node.open ? opened.add(id) : opened.delete(id));
  return node;
}

const WHY: Record<ApproveLogEntry["matchedBy"], string> = {
  auto: "otomatis",
  same: "pernah kamu izinkan",
  once: "kamu izinkan",
  site: "situs dipercaya",
  category: "jenis dipercaya",
  chat: "chat dipercaya",
  "": "",
};

function logItem(entry: ApproveLogEntry): HTMLLIElement {
  const meta = [ago(entry.ts), entry.site, entry.category && CATEGORIES[entry.category], WHY[entry.matchedBy]]
    .filter(Boolean)
    .join(" · ");
  const item = el(
    "li",
    { className: "chat" },
    el("div", { className: "chat-main" }, el("span", { className: "summary", textContent: entry.summary }), el("span", { className: "hint", textContent: meta })),
  );
  item.dataset.anchor = `log-${entry.accountId}-${entry.ts}-${entry.summary}`;
  return item;
}

function allowedItem(account: Account, item: AllowedCard): HTMLLIElement {
  const remove = button("Hapus", `forget-${account.id}-${item.id}`, () => forget(account, item));
  remove.setAttribute("aria-label", `Tanyakan lagi: ${item.label}`);
  const node = el(
    "li",
    { className: "chat" },
    el(
      "div",
      { className: "chat-main" },
      // Teks dari halaman: selalu teks biasa.
      el("span", { className: "summary", textContent: item.label }),
      el("span", { className: "hint", textContent: `diizinkan ${ago(item.ts)}` }),
    ),
    remove,
  );
  node.dataset.anchor = `allowed-${item.id}`;
  return node;
}

function accountCard(account: Account): HTMLElement {
  const { enabled, allowed } = account.autoApprove;
  const usage = usageOf(account);
  const log = ui.snap.autoApproveLog.filter((e) => e.accountId === account.id).reverse();

  const knob = button("", `switch-${account.id}`, () => toggle(account), "switch");
  knob.setAttribute("role", "switch");
  knob.setAttribute("aria-checked", String(enabled));
  knob.setAttribute("aria-label", `Izin otomatis untuk ${account.name}`);
  knob.append(el("i"), el("span", { textContent: enabled ? "Otomatis" : "Mati" }));

  const card = el(
    "article",
    { className: `project account-card color-${account.colorIndex % 10}${enabled ? " auto-on" : ""}` },
    el("div", { className: "account-top" }, who(account), knob),
    el("p", { className: usage?.stale ? "usage stale" : usage ? "usage" : "hint", textContent: usage ? `${usage.full}.` : USAGE_HINT }),
    confirmation(`auto-${account.id}`),
    allowed.length
      ? fold(
          `allowed-${account.id}`,
          `Tidak ditanya lagi (${allowed.length})`,
          el("ul", { className: "chats" }, ...allowed.map((item) => allowedItem(account, item))),
        )
      : null,
    log.length
      ? fold(
          `log-${account.id}`,
          `Riwayat izin (${log.length})`,
          el("ul", { className: "chats" }, ...log.map(logItem)),
          el("div", { className: "project-actions" }, button("Kosongkan riwayat", `clear-${account.id}`, () => clearLog(account))),
        )
      : null,
  );
  card.dataset.anchor = `account-${account.id}`;
  return card;
}

export function decisionsKey(): string {
  const { snap } = ui;
  return JSON.stringify([
    snap.accounts.map((a) => [a.id, a.name, a.sleeping, a.agentStatus, a.autoApprove, a.weeklyUsedPct, a.additionalMillions, a.usageSeenAt]),
    snap.pendingAutoApprove,
    snap.autoApproveLog,
    snap.route.kind,
    snap.phase,
    confirmKey(),
    pressingKey(),
    Math.floor(Date.now() / 60000),
  ]);
}

export function decisionsPage(): Node[] {
  const { accounts } = ui.snap;
  const on = accounts.filter((a) => a.autoApprove.enabled);
  const summary = el(
    "p",
    { className: on.length ? "auto-summary on" : "auto-summary" },
    icon("bolt"),
    el("span", { textContent: on.length ? `Izin otomatis menyala di: ${on.map((a) => a.name).join(", ")}.` : "Izin otomatis mati di semua akun." }),
  );
  return [
    el("div", { className: "view-head" }, el("h2", { textContent: "Kotak keputusan" })),
    inbox(),
    el("h3", { textContent: "Akun: token dan izin otomatis" }),
    summary,
    ...(accounts.length ? accounts.map(accountCard) : [hint("Belum ada akun.")]),
  ];
}
