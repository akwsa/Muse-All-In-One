// Aksi akun dan folder, batas akun berjalan, dan Urungkan.

import * as api from "./api";
import type { Account, Folder, Project } from "./api";
import { avatar, creature } from "./creature";
import { errorText, openDialog } from "./dialogs";
import { el } from "./dom";
import { forgetResult } from "./projects";
import { attempt, findAccount, render, setView, showToast, ui } from "./ui";

// ---------- batas akun berjalan ----------

/** Jalankan aksi yang bisa mentok batas; kalau mentok, tanya dulu lalu ulangi. */
export async function limited(action: () => Promise<void>, message: string, restore?: () => void): Promise<void> {
  try {
    await action();
  } catch (error) {
    if (errorText(error) === api.AWAKE_LIMIT) return limitDialog(action, message, restore);
    showToast(message, errorText(error));
    restore?.();
  }
}

/** Untuk dipakai di dalam dialog: isian pengguna dibawa oleh `restore`. */
export async function orAskLimit(action: () => Promise<void>, message: string, restore: () => void) {
  try {
    await action();
  } catch (error) {
    if (errorText(error) !== api.AWAKE_LIMIT) throw error;
    return () => limitDialog(action, message, restore);
  }
}

function limitDialog(action: () => Promise<void>, message: string, restore?: () => void): void {
  const { snap } = ui;
  const awake = snap.accounts.filter((a) => !a.sleeping);
  const raised = Math.max(snap.maxAwakeAccounts, awake.length) + 1;

  const choice = (value: string, ...content: (Node | string)[]) =>
    el("label", { className: "choice" }, el("input", { type: "radio", name: "choice", value, required: true }), ...content);
  const marks = (a: Account) =>
    [
      a.agentStatus === "working" && "sedang bekerja",
      a.agentStatus === "waiting-approval" && "menunggu izin",
      a.pinned && "disematkan",
      snap.newChatTracking?.accountId === a.id && "menunggu chat baru",
    ]
      .filter(Boolean)
      .join(", ");

  const choices = el(
    "fieldset",
    { className: "choices" },
    el("legend", { textContent: "Naikkan batas, atau tidurkan salah satu" }),
    raised <= 50 ? choice("raise", el("span", {}, el("b", { textContent: `Naikkan batas jadi ${raised}` }))) : null,
    ...awake.map((a) =>
      choice(
        a.id,
        avatar(a, "happy", "small"),
        el("span", {}, el("b", { textContent: a.name }), el("small", { textContent: marks(a) })),
      ),
    ),
  );

  void openDialog({
    title: `${awake.length} akun sedang berjalan`,
    art: creature(3, "penuh", "puzzled", "large"),
    body: `Batasnya ${snap.maxAwakeAccounts} akun bersamaan.`,
    extra: [choices],
    confirm: "Lanjutkan",
    cancelled: restore,
    run: async ({ choice: picked }) => {
      render(picked === "raise" ? await api.setMaxAwakeAccounts(raised) : await api.setAccountSleeping(picked, true));
      return () => void limited(action, message, restore);
    },
  });
}

// ---------- akun ----------

/** Klik di daftar: tampilkan tanpa membangunkan. */
export function view(account: Account): Promise<void> {
  return attempt(async () => {
    render(await api.viewAccount(account.id));
    setView("accounts");
  }, `${account.name} tidak bisa dibuka.`);
}

/** Tampilkan dan bangunkan. */
export function wake(account: Account): Promise<void> {
  return limited(async () => {
    render(await api.switchAccount(account.id));
    setView("accounts");
  }, `${account.name} tidak bisa dibangunkan.`);
}

export const sleep = (account: Account) =>
  attempt(async () => render(await api.setAccountSleeping(account.id, true)), `${account.name} tidak bisa ditidurkan.`);

/** Akun aktif lewat navAction; akun lain lewat retryAccountPage. */
export function reload(id: string): Promise<void> {
  return attempt(async () => {
    const account = findAccount(id);
    if (!account || account.sleeping) return;
    if (id === ui.snap.activeAccountId && account.pageState === "ready") await api.navAction("reload");
    else render(await api.retryAccountPage(id));
  }, "Halaman tidak bisa dimuat ulang.");
}

export function addDialog(value = ui.snap.nextAccountName): void {
  const restore = (name: string) => () => addDialog(name);
  void openDialog({
    title: "Tambah akun",
    art: creature(2, "baru", "happy", "large"),
    body: "Kenalan dulu, mau dipanggil apa? Setelah ditambah, halaman login muse.ai terbuka.",
    fields: [{ name: "name", label: "Nama akun", value, optional: true }],
    confirm: "Tambah",
    run: ({ name }) =>
      orAskLimit(
        async () => {
          render(await api.addAccount(name));
          setView("accounts");
        },
        "Akun tidak bisa ditambah.",
        restore(name),
      ),
  });
}

export function renameDialog(account: Account): void {
  void openDialog({
    title: "Ganti nama",
    art: avatar(account, "puzzled", "large"),
    fields: [{ name: "name", label: "Nama akun", value: account.name }],
    confirm: "Simpan",
    run: async ({ name }) => render(await api.renameAccount(account.id, name)),
  });
}

export function deleteDialog(account: Account): void {
  void openDialog({
    title: `Hapus akun "${account.name}"?`,
    art: avatar(account, "sad", "large"),
    body: "Login dan data akun ini di komputer ini ikut terhapus. Akun Muse-nya tidak terhapus.",
    confirm: "Hapus",
    danger: true,
    run: async () => render(await api.deleteAccount(account.id)),
  });
}

// ---------- folder ----------

/** Dengan akun: folder baru langsung diisi akun itu. */
export function newFolderDialog(account?: Account): void {
  void openDialog({
    title: "Folder baru",
    fields: [{ name: "name", label: "Nama folder" }],
    confirm: "Buat",
    run: async ({ name }) => {
      const before = new Set(ui.snap.folders.map((f) => f.id));
      render(await api.createFolder(name));
      const made = ui.snap.folders.find((f) => !before.has(f.id));
      if (account && made) render(await api.moveAccountToFolder(account.id, made.id));
    },
  });
}

export function renameFolderDialog(folder: Folder): void {
  void openDialog({
    title: "Ganti nama folder",
    fields: [{ name: "name", label: "Nama folder", value: folder.name }],
    confirm: "Simpan",
    run: async ({ name }) => render(await api.renameFolder(folder.id, name)),
  });
}

// ---------- hapus dengan Urungkan ----------

/**
 * Urungkan hanya mengembalikan yang dihapus ke keadaan sekarang,
 * supaya perubahan sesudah penghapusan tidak ikut hilang.
 */
function undoable(message: string, restore: () => Parameters<typeof api.restoreOrganize>): void {
  showToast(message, undefined, {
    label: "Urungkan",
    run: () => void attempt(async () => render(await api.restoreOrganize(...restore())), "Tidak bisa diurungkan."),
  });
}

const insert = <T extends { id: string }>(list: T[], item: T, index: number): T[] =>
  list.some((x) => x.id === item.id) ? list : [...list.slice(0, index), item, ...list.slice(index)];

export function deleteFolder(folder: Folder): Promise<void> {
  const index = ui.snap.folders.findIndex((f) => f.id === folder.id);
  const members = ui.snap.accounts.filter((a) => a.folderId === folder.id).map((a) => a.id);
  return attempt(async () => {
    render(await api.deleteFolder(folder.id));
    undoable(`Folder "${folder.name}" dihapus. Akunnya tetap ada.`, () => [
      insert(ui.snap.folders, folder, index),
      ui.snap.projects,
      members.map((id) => [id, folder.id]),
    ]);
  }, "Folder tidak bisa dihapus.");
}

const restoreProjects = (projects: Project[]): Parameters<typeof api.restoreOrganize> => [
  ui.snap.folders,
  projects,
  [],
];

export function deleteProject(project: Project): Promise<void> {
  const old = structuredClone(project);
  const index = ui.snap.projects.findIndex((p) => p.id === project.id);
  return attempt(async () => {
    const next = await api.deleteProject(old.id);
    forgetResult(old.id);
    render(next);
    undoable(`Proyek "${old.name}" dihapus.`, () => restoreProjects(insert(ui.snap.projects, old, index)));
  }, "Proyek tidak bisa dihapus.");
}

/** Menghapus satu chat atau catatan dari proyek. */
export function deleteFromProject(project: Project, list: "chats" | "decisions", id: string): Promise<void> {
  const index = project[list].findIndex((x) => x.id === id);
  const old = structuredClone(project[list][index]);
  return attempt(
    async () => {
      const next =
        list === "chats" ? await api.deleteSavedChat(project.id, id) : await api.deleteDecisionNote(project.id, id);
      forgetResult(id);
      render(next);
      undoable(list === "chats" ? "Chat dihapus dari proyek." : "Catatan dihapus.", () =>
        restoreProjects(
          ui.snap.projects.map((p) => (p.id === project.id ? { ...p, [list]: insert<{ id: string }>(p[list], old, index) } : p)),
        ),
      );
    },
    list === "chats" ? "Chat tidak bisa dihapus." : "Catatan tidak bisa dihapus.",
  );
}
