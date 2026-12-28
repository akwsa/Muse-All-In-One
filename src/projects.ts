// Halaman Proyek: chat tersimpan, label, status, dan catatan keputusan.

import * as api from "./api";
import type { ChatStatus, NewSideChat, Note, Project, SavedChat } from "./api";
import * as act from "./actions";
import { avatar, creature } from "./creature";
import { openDialog, type Field } from "./dialogs";
import { el, icon } from "./dom";
import { openMenu, type MenuItem } from "./menu";
import { attempt, findAccount, render, setView, showToast, ui } from "./ui";

const STATUSES: [ChatStatus, string][] = [
  ["", "Belum diatur"],
  ["running", "Berjalan"],
  ["done", "Selesai"],
  ["stuck", "Macet"],
];

const change = (action: () => Promise<api.Snapshot>, message: string) =>
  void attempt(async () => render(await action()), message);

/** Hasil pencatatan chat baru yang terakhir. */
let result: { text: string; ids: (string | null)[] } | null = null;

/** Dipanggil saat proyek atau chat dihapus, supaya keterangannya tidak tertinggal. */
export function forgetResult(id: string): void {
  if (result?.ids.includes(id)) result = null;
}

export function newSideChatMessage(event: NewSideChat): string {
  const chat = `"${event.title}"`;
  const why = {
    "project-gone": "proyeknya sudah tidak ada",
    "account-gone": "akunnya sudah dihapus",
    "account-sleeping": "akunnya tidur",
    "project-full": "proyeknya sudah penuh",
    "save-failed": "penyimpanan gagal",
  };
  if (event.status === "captured") return `Chat ${chat} tersimpan di proyek ${event.projectName}.`;
  if (event.status === "already-saved") return `Chat ${chat} sudah ada di proyek ${event.projectName}.`;
  if (event.status === "timeout") return `Chat baru ${chat} belum muncul, jadi tidak disimpan.`;
  return `Chat ${chat} tidak tersimpan: ${event.message ? why[event.message] : "ada masalah"}.`;
}

export function noteNewSideChat(event: NewSideChat): void {
  result = { text: newSideChatMessage(event), ids: [event.projectId, event.chatId] };
  showToast(result.text);
  paintProjects();
}

/** Pita "menunggu chat baru", dipakai di header dan di halaman Proyek. */
export function trackingRibbon(focusKey: string): HTMLElement | null {
  const tracking = ui.snap.newChatTracking;
  if (!tracking) return null;
  const cancel = el("button", {
    type: "button",
    className: "btn",
    textContent: "Batal",
    onclick: () => change(api.cancelNewSideChat, "Tidak bisa dibatalkan."),
  });
  cancel.setAttribute("aria-label", "Batal menunggu chat baru");
  cancel.dataset.focus = focusKey;
  const text = `Menunggu chat baru "${tracking.title}" di ${tracking.accountName}`;
  const ribbon = el(
    "div",
    { className: "tracking", title: text },
    el("span", { className: "dots" }, el("i"), el("i"), el("i")),
    el("span", { textContent: text }),
    cancel,
  );
  ribbon.setAttribute("role", "status");
  return ribbon;
}

// ---------- dialog ----------

const accountField = (value: string): Field => ({
  name: "accountId",
  label: "Akun",
  type: "select",
  value,
  options: ui.snap.accounts.map((a) => [a.id, a.name]),
});

function nameDialog(title: string, value: string, confirm: string, save: (name: string) => Promise<api.Snapshot>) {
  void openDialog({
    title,
    fields: [{ name: "name", label: "Nama proyek", value }],
    confirm,
    run: async ({ name }) => render(await save(name)),
  });
}

function chatDialog(project: Project, chat?: SavedChat): void {
  void openDialog({
    title: chat ? "Ubah chat" : "Tambah lewat tautan",
    fields: [
      { name: "title", label: "Judul", value: chat?.title, maxLength: 120 },
      { name: "url", label: "Tautan chat (https://muse.ai/…)", value: chat?.url, maxLength: 2000 },
      accountField(chat?.accountId ?? ""),
    ],
    confirm: "Simpan",
    run: async ({ title, url, accountId }) =>
      render(
        chat
          ? await api.updateSavedChat(project.id, chat.id, title, url, accountId)
          : await api.addSavedChat(project.id, title, url, accountId),
      ),
  });
}

function saveCurrentDialog(project: Project): void {
  const account = findAccount(ui.snap.activeAccountId);
  void openDialog({
    title: "Simpan chat yang terbuka",
    body: `Chat yang sedang terbuka di akun ${account?.name} disimpan ke ${project.name}.`,
    fields: [{ name: "title", label: "Judul", maxLength: 120 }],
    confirm: "Simpan",
    run: async ({ title }) => render(await api.saveCurrentChat(project.id, title)),
  });
}

function newChatDialog(project: Project, title = "", accountId = ui.snap.activeAccountId ?? ""): void {
  void openDialog({
    title: "Chat baru",
    art: creature(1, "chat", "happy", "large"),
    body: "Halaman akun dibuka. Begitu chat barumu dimulai, chat itu disimpan ke proyek.",
    fields: [{ name: "title", label: "Judul", value: title, maxLength: 120 }, accountField(accountId)],
    confirm: "Mulai",
    run: (values) =>
      act.orAskLimit(
        async () => {
          result = null;
          render(await api.startNewSideChat(project.id, values.accountId, values.title));
          setView("accounts");
        },
        "Chat baru tidak bisa dimulai.",
        () => newChatDialog(project, values.title, values.accountId),
      ),
  });
}

function tagDialog(project: Project, chat: SavedChat): void {
  void openDialog({
    title: "Tambah label",
    fields: [{ name: "tag", label: "Label", maxLength: 32 }],
    confirm: "Tambah",
    run: async ({ tag }) => render(await api.addChatTag(project.id, chat.id, tag)),
  });
}

function noteDialog(project: Project, note?: Note): void {
  void openDialog({
    title: note ? "Ubah catatan" : "Catatan keputusan baru",
    fields: [{ name: "text", label: "Keputusan", type: "textarea", value: note?.text, maxLength: 2000 }],
    confirm: "Simpan",
    run: async ({ text }) =>
      render(
        note ? await api.updateDecisionNote(project.id, note.id, text) : await api.addDecisionNote(project.id, text),
      ),
  });
}

// ---------- bagian halaman ----------

function button(label: string, focusKey: string, onclick: () => void, extra: Partial<HTMLButtonElement> = {}) {
  const node = el("button", { type: "button", className: "btn", textContent: label, onclick, ...extra });
  node.dataset.focus = focusKey;
  return node;
}

function more(focusKey: string, label: string, items: () => MenuItem[]) {
  const node = button("", focusKey, () => openMenu(focusKey, items()), {
    className: "icon-btn",
    title: label,
    ariaHasPopup: "menu",
  });
  node.setAttribute("aria-label", label);
  node.append(icon("dots"));
  return node;
}

function chatMenu(project: Project, chat: SavedChat): MenuItem[] {
  const index = project.chats.findIndex((c) => c.id === chat.id);
  const moveTo = (projectId: string, to: number) =>
    change(() => api.moveSavedChat(project.id, chat.id, projectId, to), "Chat tidak bisa dipindah.");
  const others = ui.snap.projects.filter((p) => p.id !== project.id);
  return [
    { label: "Ubah", run: () => chatDialog(project, chat) },
    { label: "Naikkan", disabled: index === 0, run: () => moveTo(project.id, index - 1) },
    { label: "Turunkan", disabled: index === project.chats.length - 1, run: () => moveTo(project.id, index + 1) },
    {
      label: "Pindah ke proyek",
      disabled: !others.length,
      sub: () => others.map((p) => ({ label: p.name, run: () => moveTo(p.id, p.chats.length) })),
    },
    { label: "Hapus", danger: true, run: () => void act.deleteFromProject(project, "chats", chat.id) },
  ];
}

function chatRow(project: Project, chat: SavedChat): HTMLLIElement {
  const owner = findAccount(chat.accountId);
  const open = () =>
    void act.limited(async () => {
      render(await api.openSavedChat(project.id, chat.id));
      setView("accounts");
    }, "Chat tidak bisa dibuka.");

  const title = owner
    ? button(chat.title, `chat-${chat.id}`, open, { className: "chat-title", title: `Buka ${chat.title}` })
    : el("span", { className: "chat-title gone", textContent: chat.title });

  const status = el(
    "select",
    {
      className: `chat-status status-${chat.status || "none"}`,
      onchange: () =>
        change(() => api.setChatStatus(project.id, chat.id, status.value as ChatStatus), "Status tidak bisa diubah."),
    },
    ...STATUSES.map(([value, textContent]) => el("option", { value, textContent })),
  );
  status.value = chat.status;
  status.setAttribute("aria-label", `Status ${chat.title}`);
  status.dataset.focus = `status-${chat.id}`;

  const tags = chat.tags.map((tag) => {
    const remove = button(
      `${tag} ×`,
      `tag-${chat.id}-${tag}`,
      () => change(() => api.removeChatTag(project.id, chat.id, tag), "Label tidak bisa dihapus."),
      { className: "tag-chip", title: `Hapus label ${tag}` },
    );
    remove.setAttribute("aria-label", `Hapus label ${tag}`);
    return remove;
  });

  return el(
    "li",
    { className: "chat" },
    owner
      ? avatar(owner, owner.sleeping ? "sleeping" : "happy", owner.sleeping ? "small dim" : "small")
      : creature(9, "hilang", "puzzled", "small"),
    el(
      "div",
      { className: "chat-main" },
      title,
      el(
        "div",
        { className: "chat-meta" },
        owner
          ? el("span", { textContent: owner.sleeping ? `${owner.name} · tidur` : owner.name })
          : el("span", { className: "danger-text", textContent: "Akunnya sudah dihapus" }),
        owner ? null : button("Pilih akun lain", `pick-${chat.id}`, () => chatDialog(project, chat), { className: "tag-chip" }),
        ...tags,
        chat.tags.length < 12
          ? button("+ label", `addtag-${chat.id}`, () => tagDialog(project, chat), { className: "tag-chip add" })
          : null,
      ),
    ),
    status,
    more(`chatmenu-${chat.id}`, `Menu chat ${chat.title}`, () => chatMenu(project, chat)),
  );
}

function noteRow(project: Project, note: Note): HTMLLIElement {
  const date = new Date(note.updatedAt * 1000).toLocaleDateString("id-ID", { dateStyle: "medium" });
  return el(
    "li",
    { className: "note" },
    el("p", { textContent: note.text }),
    el(
      "div",
      { className: "chat-meta" },
      el("span", { textContent: date }),
      button("Ubah", `note-${note.id}`, () => noteDialog(project, note), { className: "tag-chip" }),
      button("Hapus", `notedel-${note.id}`, () => void act.deleteFromProject(project, "decisions", note.id), {
        className: "tag-chip",
      }),
    ),
  );
}

function projectCard(project: Project, index: number): HTMLElement {
  const toggle = button(
    "",
    `project-${project.id}`,
    () => change(() => api.setProjectCollapsed(project.id, !project.collapsed), "Proyek tidak bisa dilipat."),
    { className: "group-toggle" },
  );
  toggle.append(
    icon("chevron"),
    el("span", { textContent: project.name }),
    el("small", { textContent: `${project.chats.length} chat` }),
  );
  toggle.setAttribute("aria-expanded", String(!project.collapsed));

  const shift = (to: number) => change(() => api.moveProject(project.id, to), "Proyek tidak bisa dipindah.");
  const head = el(
    "div",
    { className: "project-head" },
    el("h3", {}, toggle),
    more(`projectmenu-${project.id}`, `Menu proyek ${project.name}`, () => [
      {
        label: "Ganti nama",
        run: () => nameDialog("Ganti nama proyek", project.name, "Simpan", (n) => api.renameProject(project.id, n)),
      },
      { label: "Naikkan", disabled: index === 0, run: () => shift(index - 1) },
      { label: "Turunkan", disabled: index === ui.snap.projects.length - 1, run: () => shift(index + 1) },
      { label: "Hapus proyek", danger: true, run: () => void act.deleteProject(project) },
    ]),
  );
  if (project.collapsed) return el("article", { className: "project" }, head);

  const active = findAccount(ui.snap.activeAccountId);
  return el(
    "article",
    { className: "project" },
    head,
    el(
      "div",
      { className: "project-actions" },
      button("Chat baru", `newchat-${project.id}`, () => newChatDialog(project), {
        className: "btn primary",
        disabled: !ui.snap.accounts.length,
      }),
      button("Simpan chat terbuka", `save-${project.id}`, () => saveCurrentDialog(project), {
        disabled: !active || active.sleeping,
        title: !active || active.sleeping ? "Buka dan bangunkan akunnya dulu" : "",
      }),
      button("Tambah tautan", `link-${project.id}`, () => chatDialog(project), { disabled: !ui.snap.accounts.length }),
    ),
    project.chats.length
      ? el("ul", { className: "chats" }, ...project.chats.map((c) => chatRow(project, c)))
      : el("p", { className: "hint", textContent: "Belum ada chat tersimpan." }),
    el("h4", { textContent: "Catatan keputusan" }),
    project.decisions.length
      ? el("ul", { className: "notes" }, ...project.decisions.map((n) => noteRow(project, n)))
      : null,
    el("div", { className: "project-actions" }, button("Tambah catatan", `addnote-${project.id}`, () => noteDialog(project))),
  );
}

export function projectsKey(): string {
  const { snap } = ui;
  return JSON.stringify([
    snap.projects,
    snap.accounts.map((a) => [a.id, a.name, a.sleeping]),
    snap.activeAccountId,
    snap.newChatTracking,
    result,
  ]);
}

let paintProjects = () => {};
export const onProjectsChanged = (paint: () => void) => (paintProjects = paint);

export function projectsPage(): Node[] {
  const { projects } = ui.snap;
  const add = () => nameDialog("Proyek baru", "", "Buat", api.createProject);
  const head = el(
    "div",
    { className: "view-head" },
    el("h2", { textContent: "Proyek" }),
    projects.length ? button("Proyek baru", "new-project", add, { className: "btn primary" }) : null,
  );
  const banners = [
    trackingRibbon("cancel-view"),
    result ? el("p", { className: "result", textContent: result.text }) : null,
  ];
  const body = projects.length
    ? projects.map(projectCard)
    : [
        el(
          "div",
          { className: "card" },
          creature(7, "proyek", "happy", "large"),
          el("h3", { textContent: "Belum ada proyek" }),
          el("p", { textContent: "Kumpulkan chat penting dan catatan keputusan di satu tempat." }),
          button("Proyek baru", "new-project", add, { className: "btn primary" }),
        ),
      ];
  return [head, ...banners.filter((n): n is HTMLElement => !!n), ...body];
}
