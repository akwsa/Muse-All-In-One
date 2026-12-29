// Satu-satunya pintu UI ke kode inti. UI tidak memanggil invoke langsung.
// Di dalam aplikasi: kode inti asli. Di browser biasa (npm run dev): data contoh.

/// <reference types="vite/client" />

import { invoke, isTauri } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type {
  AutoLockMinutes,
  AccountsExport,
  AccountsFile,
  BackupSummary,
  ChatStatus,
  CleanUpReport,
  CoreEvents,
  ExportReport,
  Folder,
  Isolation,
  MediaKind,
  NavAction,
  Project,
  Route,
  Snapshot,
} from "./types";

export type * from "./types";
export { LANGUAGES, TIMEZONES } from "./tempat";

const sample = import.meta.env.DEV && !isTauri() ? import("./contoh") : null;

async function call<T>(command: string, args: Record<string, unknown> = {}): Promise<T> {
  if (sample) return (await sample).sampleInvoke(command, args) as T;
  return newest(await invoke<T>(command, args));
}

let latest: Snapshot | null = null;

/**
 * Jawaban perintah dan "state-changed" bisa tiba terbalik. Snapshot yang lebih
 * tua dari yang sudah diterima diganti, supaya layar tidak mundur.
 */
function newest<T>(value: T): T {
  const revision = (value as Snapshot | null)?.revision;
  if (typeof revision !== "number") return value;
  if (latest && latest.revision > revision) return latest as T;
  latest = value as Snapshot;
  return value;
}

/** Pasang pendengar. Hasilnya fungsi untuk melepasnya. */
export async function on<K extends keyof CoreEvents>(
  event: K,
  handler: (payload: CoreEvents[K]) => void,
): Promise<() => void> {
  if (sample) return (await sample).sampleListen(event, handler);
  return listen<CoreEvents[K]>(event, (e) => handler(newest(e.payload)));
}

// Aplikasi
export const getSnapshot = () => call<Snapshot>("get_snapshot");
/** Piksel CSS dari pojok kiri atas jendela. */
export const setViewBounds = (x: number, y: number, width: number, height: number) =>
  call<void>("set_view_bounds", { x, y, width, height });
/** true sebelum dialog atau halaman aplikasi tampil di area kanan. */
export const setModalOpen = (open: boolean) => call<void>("set_modal_open", { open });
export const setSidebarOpen = (open: boolean) => call<Snapshot>("set_sidebar_open", { open });

// Akun. Menambah atau membangunkan akun melempar AWAKE_LIMIT kalau batas akun
// berjalan sudah penuh dan tidak ada yang boleh ditidurkan otomatis.
export const AWAKE_LIMIT = "awake-limit";
export const addAccount = (name: string) => call<Snapshot>("add_account", { name });
/** Menampilkan akun tanpa membangunkannya. Untuk klik di daftar akun. */
export const viewAccount = (accountId: string) => call<Snapshot>("view_account", { accountId });
/** Menampilkan akun dan membangunkannya kalau tidur. Untuk tombol "Bangunkan". */
export const switchAccount = (accountId: string) => call<Snapshot>("switch_account", { accountId });
export const renameAccount = (accountId: string, name: string) =>
  call<Snapshot>("rename_account", { accountId, name });
/** Data login di komputer ikut terhapus. Minta konfirmasi dulu. */
export const deleteAccount = (accountId: string) => call<Snapshot>("delete_account", { accountId });
/** Untuk akun aktif. */
export const navAction = (action: NavAction) => call<void>("nav_action", { action });
/** Untuk halaman gagal, berhenti, atau terlalu lama memuat. */
export const retryAccountPage = (accountId: string) =>
  call<Snapshot>("retry_account_page", { accountId });

// Tidur, sematan, folder
export const setAccountSleeping = (accountId: string, sleeping: boolean) =>
  call<Snapshot>("set_account_sleeping", { accountId, sleeping });
/** 1 sampai 50. */
export const setMaxAwakeAccounts = (count: number) =>
  call<Snapshot>("set_max_awake_accounts", { count });
/** Menidurkan semua akun selain yang di layar. */
export const cleanUp = () => call<CleanUpReport>("clean_up");
export const setAccountPinned = (accountId: string, pinned: boolean) =>
  call<Snapshot>("set_account_pinned", { accountId, pinned });
export const createFolder = (name: string) => call<Snapshot>("create_folder", { name });
export const renameFolder = (folderId: string, name: string) =>
  call<Snapshot>("rename_folder", { folderId, name });
/** Akunnya tidak ikut terhapus. */
export const deleteFolder = (folderId: string) => call<Snapshot>("delete_folder", { folderId });
export const setFolderCollapsed = (folderId: string, collapsed: boolean) =>
  call<Snapshot>("set_folder_collapsed", { folderId, collapsed });
export const moveFolder = (folderId: string, toIndex: number) =>
  call<Snapshot>("move_folder", { folderId, toIndex });
/** null mengeluarkan akun dari folder. */
export const moveAccountToFolder = (accountId: string, folderId: string | null) =>
  call<Snapshot>("move_account_to_folder", { accountId, folderId });

// Proyek
export const createProject = (name: string) => call<Snapshot>("create_project", { name });
export const renameProject = (projectId: string, name: string) =>
  call<Snapshot>("rename_project", { projectId, name });
export const deleteProject = (projectId: string) => call<Snapshot>("delete_project", { projectId });
export const setProjectCollapsed = (projectId: string, collapsed: boolean) =>
  call<Snapshot>("set_project_collapsed", { projectId, collapsed });
export const moveProject = (projectId: string, toIndex: number) =>
  call<Snapshot>("move_project", { projectId, toIndex });
export const addSavedChat = (projectId: string, title: string, url: string, accountId: string) =>
  call<Snapshot>("add_saved_chat", { projectId, title, url, accountId });
/** Menyimpan halaman akun yang sedang di layar. */
export const saveCurrentChat = (projectId: string, title: string) =>
  call<Snapshot>("save_current_chat", { projectId, title });
export const updateSavedChat = (
  projectId: string,
  chatId: string,
  title: string,
  url: string,
  accountId: string,
) => call<Snapshot>("update_saved_chat", { projectId, chatId, title, url, accountId });
export const deleteSavedChat = (projectId: string, chatId: string) =>
  call<Snapshot>("delete_saved_chat", { projectId, chatId });
export const moveSavedChat = (
  fromProjectId: string,
  chatId: string,
  toProjectId: string,
  toIndex: number,
) => call<Snapshot>("move_saved_chat", { fromProjectId, chatId, toProjectId, toIndex });
/** Akunnya ikut dibangunkan, jadi bisa melempar AWAKE_LIMIT. */
export const openSavedChat = (projectId: string, chatId: string) =>
  call<Snapshot>("open_saved_chat", { projectId, chatId });
/** Bisa melempar AWAKE_LIMIT. Hasil akhirnya datang lewat "new-side-chat". */
export const startNewSideChat = (projectId: string, accountId: string, title: string) =>
  call<Snapshot>("start_new_side_chat", { projectId, accountId, title });
export const cancelNewSideChat = () => call<Snapshot>("cancel_new_side_chat");
export const addChatTag = (projectId: string, chatId: string, tag: string) =>
  call<Snapshot>("add_chat_tag", { projectId, chatId, tag });
export const removeChatTag = (projectId: string, chatId: string, tag: string) =>
  call<Snapshot>("remove_chat_tag", { projectId, chatId, tag });
export const setChatStatus = (projectId: string, chatId: string, status: ChatStatus) =>
  call<Snapshot>("set_chat_status", { projectId, chatId, status });
export const addDecisionNote = (projectId: string, text: string) =>
  call<Snapshot>("add_decision_note", { projectId, text });
export const updateDecisionNote = (projectId: string, noteId: string, text: string) =>
  call<Snapshot>("update_decision_note", { projectId, noteId, text });
export const deleteDecisionNote = (projectId: string, noteId: string) =>
  call<Snapshot>("delete_decision_note", { projectId, noteId });
/** Untuk Urungkan: kirim balik isi folder dan proyek dari sebelum dihapus. */
export const restoreOrganize = (
  folders: Folder[],
  projects: Project[],
  accountFolders: [accountId: string, folderId: string | null][],
) => call<Snapshot>("restore_organize", { folders, projects, accountFolders });

// VPN. Berlaku untuk semua akun sekaligus.
/** { kind: "direct" } mematikan VPN dan memakai IP asli. Minta konfirmasi dulu. */
export const setRoute = (pref: Route) => call<Snapshot>("set_route", { pref });
export const retryRoute = () => call<Snapshot>("retry_route");
/** Lokasi berkas yang dipilih, atau null kalau dibatalkan. */
export const pickConfFile = () => call<string | null>("pick_conf_file");
/** profileId hanya untuk impor ulang. Profil yang masuk langsung terpilih. */
export const importProfile = (name: string, path: string, profileId: string | null = null) =>
  call<Snapshot>("import_profile", { provider: "", name, path, profileId });
/** Hapus teksnya dari layar setelah dikirim. Isinya rahasia. */
export const importProfileText = (name: string, text: string, profileId: string | null = null) =>
  call<Snapshot>("import_profile_text", { provider: "", name, text, profileId });
/** Saat VPN menyala, langsung menyambung lewat profil ini. */
export const selectProfile = (profileId: string) =>
  call<Snapshot>("select_profile", { profileId });
export const renameProfile = (profileId: string, name: string) =>
  call<Snapshot>("rename_profile", { profileId, name });
/** Minta konfirmasi dulu. */
export const deleteProfile = (profileId: string) =>
  call<Snapshot>("delete_profile", { profileId });
/** Memeriksa ulang publicIp dan directIp. */
export const checkIp = () => call<Snapshot>("check_ip");
/** Dibuka di halaman akun aktif. Tutup halaman aplikasi (setModalOpen(false)) dulu. */
export const openLeakTest = () => call<Snapshot>("open_leak_test");

// Privasi
/** Kirim objek lengkap. Halaman akun dimuat ulang kalau nilainya berubah. */
export const setIsolation = (settings: Isolation) =>
  call<Snapshot>("set_isolation", { settings });
export const setMediaPermission = (
  accountId: string,
  host: string,
  kind: MediaKind,
  decision: "once" | "always" | "block",
) => call<Snapshot>("set_media_permission", { accountId, host, kind, decision });
/** Kembali ke "tanya dulu". Halaman akunnya dimuat ulang. */
export const revokeMediaPermission = (accountId: string, host: string, kind: MediaKind) =>
  call<Snapshot>("revoke_media_permission", { accountId, host, kind });

// Izin otomatis. Berlaku per akun, bawaan mati.
export const AUTO_APPROVE_WARNING = "auto-approve-warning-required";
/**
 * Menyalakan pertama kali melempar AUTO_APPROVE_WARNING. Tampilkan peringatan,
 * lalu ulangi dengan acknowledgeWarning true setelah pengguna setuju.
 */
export const setAutoApprove = (accountId: string, enabled: boolean, acknowledgeWarning = false) =>
  call<Snapshot>("set_auto_approve", { accountId, enabled, acknowledgeWarning });
/**
 * Izinkan satu kartu ini dan ingat: permintaan yang sama di akun ini tidak ditanya
 * lagi. Kirim card.text persis seperti yang ditampilkan. Selesai setelah halaman
 * memastikan tombolnya ditekan, dan melempar pesan kalau kartunya berubah, hilang,
 * atau canAllow-nya false.
 */
export const allowCard = (accountId: string, fingerprint: string, text: string) =>
  call<Snapshot>("allow_card", { accountId, fingerprint, text });
/** Lupakan satu isi autoApprove.allowed: permintaan itu ditanya lagi. */
export const forgetAllowedCard = (accountId: string, id: string) =>
  call<Snapshot>("forget_allowed_card", { accountId, id });
/** Riwayat satu akun. */
export const clearAutoApproveLog = (accountId: string) =>
  call<Snapshot>("clear_auto_approve_log", { accountId });

// Unduhan, pemberitahuan, jendela
/** Lokasi folder yang dipilih, atau null kalau dibatalkan. */
export const pickDownloadDir = () => call<string | null>("pick_download_dir");
/** null kembali ke folder Unduhan bawaan. */
export const setDownloadDir = (path: string | null) =>
  call<Snapshot>("set_download_dir", { path });
export const setNotifications = (enabled: boolean) =>
  call<Snapshot>("set_notification_settings", { enabled, sound: false });
/** 0,5 sampai 1,5. Untuk halaman Muse semua akun. */
export const setZoom = (zoom: number) => call<Snapshot>("set_zoom", { zoom });
export const setAppSettings = (closeToTray: boolean, autoLockMinutes: AutoLockMinutes) =>
  call<Snapshot>("set_app_settings", { closeToTray, autoLockMinutes });

// Kunci aplikasi. Kosongkan kotak password setelah dikirim.
/**
 * Memasang, mengganti, atau mematikan (newPassword null) password kunci. Paling
 * sedikit 6 huruf atau angka. currentPassword wajib kalau lockEnabled.
 */
export const setLockPassword = (newPassword: string | null, currentPassword: string | null) =>
  call<Snapshot>("set_lock_password", { newPassword, currentPassword });
export const lockNow = () => call<Snapshot>("lock_now");
/** Password salah melempar pesan berisi lama tunggu sebelum boleh mencoba lagi. */
export const unlockApp = (password: string) => call<Snapshot>("unlock_app", { password });
/** Menghapus semua akun beserta login, profil VPN, proyek, dan pengaturan. Bisa dipakai saat terkunci. */
export const resetAppData = () => call<Snapshot>("reset_app_data");

// Cadangan. Password di sini dibuat pengguna untuk berkasnya, bukan password Muse.
/** Membuka jendela simpan. null kalau dibatalkan. Password paling sedikit 8 huruf atau angka. */
export const exportBackup = (password: string) =>
  call<ExportReport | null>("export_backup", { password });
export const pickBackupFile = () => call<string | null>("pick_backup_file");
/** Memeriksa cadangan tanpa mengubah apa pun. Tampilkan hasilnya sebelum importBackup. */
export const readBackup = (path: string, password: string) =>
  call<BackupSummary>("read_backup", { path, password });
/** Mengganti semua isi aplikasi dengan isi cadangan. */
export const importBackup = (path: string, password: string) =>
  call<Snapshot>("import_backup", { path, password });

// Backup profil: akun pilihan beserta login Muse. Hanya menambah akun saat dibuka.
/** Membuka jendela simpan. null kalau dibatalkan. Password paling sedikit 10 huruf atau angka. */
export const exportAccounts = (accountIds: string[], password: string) =>
  call<AccountsExport | null>("export_accounts", { accountIds, password });
export const pickAccountsFile = () => call<string | null>("pick_accounts_file");
/** Memeriksa berkas tanpa mengubah apa pun. */
export const readAccountsFile = (path: string, password: string) =>
  call<AccountsFile>("read_accounts_file", { path, password });
/** Menambah akun yang dipilih (indexes dari readAccountsFile). Akun lama tidak berubah. */
export const importAccounts = (path: string, password: string, indexes: number[]) =>
  call<Snapshot>("import_accounts", { path, password, indexes });
