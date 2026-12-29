// Panel daftar akun: cari, filter, sematan, folder.

import * as api from "./api";
import type { Account, Folder } from "./api";
import * as act from "./actions";
import { avatar, creature } from "./creature";
import { showAccount } from "./decisions";
import { byId, el, icon } from "./dom";
import { closeMenu, openMenu, type MenuItem } from "./menu";
import { openProfilePage, saveProfileDialog } from "./profile";
import { MOOD_OF, statusOf, waitingForVpn } from "./status";
import { attempt, hooks, render, ui } from "./ui";
import { USAGE_HINT, usageOf } from "./usage";

type Filter = "all" | "awake" | "asleep" | "sign-in";

const FILTERS: [Filter, string, (a: Account) => boolean][] = [
  ["all", "Semua", () => true],
  ["awake", "Berjalan", (a) => !a.sleeping],
  ["asleep", "Tidur", (a) => a.sleeping],
  ["sign-in", "Perlu login", (a) => a.sessionStatus === "may-need-sign-in"],
];

let filter: Filter = "all";
/** Untuk gerak sekali saat akun baru muncul atau pilihan berpindah. */
let knownIds: Set<string> | null = null;
let shownActive: string | null = null;

const list = byId<HTMLUListElement>("accounts");
const search = byId<HTMLInputElement>("search");

const move = (account: Account, folderId: string | null) =>
  void attempt(async () => render(await api.moveAccountToFolder(account.id, folderId)), "Akun tidak bisa dipindah.");

function accountMenu(account: Account): MenuItem[] {
  const folders = (): MenuItem[] => [
    ...ui.snap.folders.map((f) => ({
      label: f.name,
      disabled: account.folderId === f.id,
      run: () => move(account, f.id),
    })),
    { label: "Tanpa folder", disabled: !account.folderId, run: () => move(account, null) },
    { label: "Folder baru…", run: () => act.newFolderDialog(account) },
  ];
  return [
    account.sleeping
      ? { label: "Bangunkan", run: () => void act.wake(account) }
      : { label: "Tidurkan", run: () => void act.sleep(account) },
    {
      label: account.pinned ? "Lepas sematan" : "Sematkan",
      run: () =>
        void attempt(
          async () => render(await api.setAccountPinned(account.id, !account.pinned)),
          "Sematan tidak bisa diubah.",
        ),
    },
    { label: "Pindah ke folder", sub: folders },
    { label: "Token dan izin otomatis", run: () => showAccount(account.id) },
    {
      label: "Simpan ke backup profil…",
      run: () => {
        openProfilePage();
        saveProfileDialog(account.id);
      },
    },
    { label: "Ganti nama", run: () => act.renameDialog(account) },
    { label: "Muat ulang", disabled: account.sleeping, run: () => void act.reload(account.id) },
    { label: "Hapus", danger: true, run: () => act.deleteDialog(account) },
  ];
}

function folderMenu(folder: Folder): MenuItem[] {
  const index = ui.snap.folders.findIndex((f) => f.id === folder.id);
  const shift = (to: number) =>
    void attempt(async () => render(await api.moveFolder(folder.id, to)), "Folder tidak bisa dipindah.");
  return [
    { label: "Ganti nama", run: () => act.renameFolderDialog(folder) },
    { label: "Naikkan", disabled: index === 0, run: () => shift(index - 1) },
    { label: "Turunkan", disabled: index === ui.snap.folders.length - 1, run: () => shift(index + 1) },
    { label: "Hapus folder", danger: true, run: () => void act.deleteFolder(folder) },
  ];
}

function moreButton(focusKey: string, label: string, items: () => MenuItem[]) {
  const button = el("button", {
    type: "button",
    className: "icon-btn row-more",
    title: label,
    ariaHasPopup: "menu",
    onclick: () => openMenu(focusKey, items()),
  });
  button.setAttribute("aria-label", label);
  button.dataset.focus = focusKey;
  button.append(icon("dots"));
  return button;
}

function row(account: Account): HTMLLIElement {
  const status = statusOf(account, waitingForVpn(ui.snap));
  const selected = account.id === ui.snap.activeAccountId;
  const badge = el("span", { className: `badge badge-${status.kind}` });
  if (status.kind === "failed") badge.append(icon("warning"));
  if (status.kind === "sleeping") badge.append(icon("moon"));
  if (status.kind === "loading" || status.kind === "working") badge.append(el("i"), el("i"), el("i"));
  const mark = { done: "✓", approval: "!", stuck: "?" }[status.kind as "done" | "approval" | "stuck"];
  if (mark) badge.textContent = mark;
  const usage = usageOf(account);
  const auto = account.autoApprove.enabled;
  const details = [status.text, usage?.full ?? USAGE_HINT, auto ? "Izin otomatis menyala" : ""].filter(Boolean).join(" · ");

  const main = el(
    "button",
    {
      type: "button",
      className: "row-main",
      title: `${account.name} · ${details}`,
      onclick: () => {
        hooks.peek(false);
        void act.view(account);
      },
    },
    el(
      "span",
      { className: "avatar-wrap" },
      avatar(account, MOOD_OF[status.kind], account.sleeping ? "dim" : ""),
      badge,
      auto ? el("span", { className: "auto-mark" }, icon("bolt")) : null,
    ),
    el(
      "span",
      { className: "row-text" },
      el("span", { className: "row-name", textContent: account.name }),
      el("span", { className: "row-status", textContent: status.text }),
      usage ? el("span", { className: usage.stale ? "row-usage stale" : "row-usage", textContent: usage.short }) : null,
    ),
    usage ? el("span", { className: usage.stale ? "row-mini stale" : "row-mini", textContent: usage.mini }) : null,
  );
  main.dataset.focus = `open-${account.id}`;
  if (selected) main.setAttribute("aria-current", "true");

  const moreKey = `more-${account.id}`;
  const more = moreButton(moreKey, `Menu akun ${account.name}`, () => accountMenu(account));
  const item = el("li", { className: selected ? "row selected" : "row" }, main, more);
  item.dataset.id = account.id;
  if (knownIds && !knownIds.has(account.id)) item.classList.add("is-new");
  else if (selected && shownActive !== null && shownActive !== account.id) item.classList.add("is-picked");
  item.oncontextmenu = (event) => {
    event.preventDefault();
    openMenu(moreKey, accountMenu(account));
  };
  return item;
}

const heading = (text: string) => el("li", { className: "group" }, el("span", { textContent: text }));
const note = (text: string) => el("li", { className: "group-note", textContent: text });

function folderHeading(folder: Folder, open: boolean, count: number, locked: boolean): HTMLLIElement {
  const toggle = el(
    "button",
    {
      type: "button",
      className: "group-toggle",
      title: folder.name,
      // Saat mencari atau menyaring, semua folder dibuka.
      disabled: locked,
      onclick: () =>
        void attempt(
          async () => render(await api.setFolderCollapsed(folder.id, !folder.collapsed)),
          "Folder tidak bisa dilipat.",
        ),
    },
    icon("chevron"),
    el("span", { textContent: folder.name }),
    el("small", { textContent: String(count) }),
  );
  toggle.setAttribute("aria-expanded", String(open));
  toggle.dataset.focus = `fold-${folder.id}`;
  return el(
    "li",
    { className: "group folder" },
    toggle,
    moreButton(`folder-${folder.id}`, `Menu folder ${folder.name}`, () => folderMenu(folder)),
  );
}

function rows(compact: boolean): HTMLLIElement[] {
  const { accounts, folders } = ui.snap;
  // Panel sempit tidak punya kotak cari, jadi pencarian tidak boleh menyembunyikan apa pun.
  const query = compact ? "" : search.value.trim().toLocaleLowerCase("id");
  const test = FILTERS.find(([id]) => id === (compact ? "all" : filter))![2];
  const filtering = !!query || (!compact && filter !== "all");
  const folderName = (a: Account) => folders.find((f) => f.id === a.folderId)?.name ?? "";
  const shown = accounts.filter(
    (a) =>
      test(a) &&
      (!query || [a.name, folderName(a)].some((text) => text.toLocaleLowerCase("id").includes(query))),
  );

  const out: HTMLLIElement[] = [];
  const pinned = shown.filter((a) => a.pinned);
  if (pinned.length) out.push(heading("Disematkan"), ...pinned.map(row));

  for (const folder of folders) {
    const inside = shown.filter((a) => a.folderId === folder.id && !a.pinned);
    const nameHit = !!query && filter === "all" && folder.name.toLocaleLowerCase("id").includes(query);
    if (filtering && !inside.length && !nameHit) continue;
    const open = filtering || !folder.collapsed;
    out.push(folderHeading(folder, open, inside.length, filtering));
    if (!open) continue;
    if (inside.length) out.push(...inside.map(row));
    else {
      const elsewhere = accounts.some((a) => a.folderId === folder.id);
      out.push(note(elsewhere ? "Akunnya ada di Disematkan." : "Folder masih kosong."));
    }
  }

  const loose = shown.filter((a) => !a.pinned && !folders.some((f) => f.id === a.folderId));
  if (loose.length) {
    if (out.length) out.push(heading("Lainnya"));
    out.push(...loose.map(row));
  }

  if (filtering && !out.length) {
    out.push(
      el(
        "li",
        { className: "no-result" },
        creature(9, "cari", "puzzled"),
        el("p", { textContent: "Tidak ada hasil." }),
        el("button", {
          type: "button",
          className: "btn",
          textContent: "Tampilkan semua",
          onclick: () => {
            search.value = "";
            setFilter("all");
            search.focus();
          },
        }),
      ),
    );
  }
  return out;
}

function setFilter(next: Filter): void {
  filter = next;
  for (const chip of byId("filters").querySelectorAll("button")) {
    chip.setAttribute("aria-pressed", String(chip.dataset.filter === filter));
  }
  renderList();
}

export function renderList(): void {
  const compact = byId("app").classList.contains("compact");
  const focused = (document.activeElement as HTMLElement | null)?.dataset.focus;
  const scroll = list.scrollTop;
  list.replaceChildren(...rows(compact));
  list.scrollTop = scroll;
  if (focused) list.querySelector<HTMLElement>(`[data-focus="${CSS.escape(focused)}"]`)?.focus({ preventScroll: true });
  const total = ui.snap.accounts.length;
  byId("count").textContent = total ? String(total) : "";
  byId("finder").hidden = !total;
}

/** Dipanggil sekali sesudah satu gambar penuh, supaya gerak tidak berulang. */
export function rememberShown(): void {
  knownIds = new Set(ui.snap.accounts.map((a) => a.id));
  shownActive = ui.snap.activeAccountId;
}

export function setupList(): void {
  byId("filters").append(
    ...FILTERS.map(([id, label]) => {
      const chip = el("button", { type: "button", textContent: label, onclick: () => setFilter(id) });
      chip.dataset.filter = id;
      chip.setAttribute("aria-pressed", String(id === filter));
      return chip;
    }),
  );
  search.addEventListener("input", renderList);
  list.addEventListener("scroll", () => closeMenu());
  const find = byId<HTMLButtonElement>("find");
  find.append(icon("search"));
  find.onclick = () => {
    hooks.peek(true);
    search.focus();
  };
  search.addEventListener("keydown", (event) => {
    if (event.key === "Escape" && !search.value) hooks.peek(false);
  });
  const add = byId<HTMLButtonElement>("add");
  add.append(icon("plus"));
  add.dataset.focus = "add";
  add.onclick = () => act.addDialog();
  const folder = byId<HTMLButtonElement>("add-folder");
  folder.append(icon("folderPlus"));
  folder.dataset.focus = "add-folder";
  folder.onclick = () => act.newFolderDialog();
}
