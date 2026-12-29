// Data dari kode inti. Penjelasan arti tiap isi ada di Docs/KONTRAK.md bagian 4.

export type PageState = "loading" | "ready" | "failed" | "crashed";
export type Phase = "off" | "connecting" | "connected" | "failed";
export type AgentStatus = "idle" | "working" | "done" | "stuck" | "waiting-approval" | "unknown";
export type SessionStatus = "never-opened" | "may-need-sign-in" | "active";

export interface Account {
  id: string;
  name: string;
  /** 0 sampai 9. Tetap milik akun itu walau akun lain dihapus. */
  colorIndex: number;
  email: string | null;
  emailAutofill: boolean;
  sleeping: boolean;
  pinned: boolean;
  folderId: string | null;
  lastUrl: string | null;
  /** Detik Unix. */
  lastActiveAt: number | null;
  sessionStatus: SessionStatus;
  /** null saat tidur atau halamannya belum pernah dibuka. */
  pageState: PageState | null;
  /** Rincian teknis berbahasa Inggris, untuk "Lihat detail". */
  pageError: string | null;
  agentStatus: AgentStatus;
  statusSince: number | null;
  /** Persen token mingguan yang TERPAKAI. Sisa = 100 - nilai. null: belum diketahui. */
  weeklyUsedPct: number | null;
  /** Token tambahan yang tersisa, dalam juta. */
  additionalMillions: number | null;
  /** Kapan angka token terakhir dibaca dari halaman Usage. Detik Unix. */
  usageSeenAt: number | null;
  autoApprove: AutoApprove;
}

export type CardCategory =
  | "open-site"
  | "download"
  | "send-email"
  | "send-message"
  | "post"
  | "upload"
  | "connector"
  | "device";

export interface AutoApprove {
  enabled: boolean;
  /** Peringatan pertama sudah disetujui untuk akun ini. */
  warned: boolean;
  /** Kartu yang pernah diizinkan pengguna dari aplikasi. Yang sama ditekan sendiri. Paling banyak 100. */
  allowed: AllowedCard[];
}

export interface AllowedCard {
  id: string;
  /** Pertanyaan kartunya. Tampilkan sebagai teks biasa. */
  label: string;
  /** Kapan diizinkan. Detik Unix. */
  ts: number;
}

/** Kartu izin yang menunggu keputusan pengguna. */
export interface PendingCard {
  accountId: string;
  /** Pengenal kartu di dalam akunnya. */
  fingerprint: string;
  /** Situs yang disebut kartu. Bisa kosong, bisa lebih dari satu. */
  sites: string[];
  category: CardCategory | null;
  /** Kosong kalau chatnya tidak dikenali. */
  chat: string;
  /** Teks kartu dari halaman Muse, paling panjang 240 huruf. Tampilkan sebagai teks biasa. */
  summary: string;
  /** Teks kartu selengkapnya, sampai 2000 huruf. Wajib tampil utuh sebelum allowCard. */
  text: string;
  /** Kenapa kartu ini tidak ditekan sendiri. */
  reason: "payment" | "sensitive" | "network" | "unclear";
  /** false: hanya bisa dijawab di halaman Muse, jangan tampilkan tombol izinkan. */
  canAllow: boolean;
  /** Detik Unix. */
  firstSeen: number;
}

/** Satu kartu yang ditekan otomatis. */
export interface ApproveLogEntry {
  /** Detik Unix. */
  ts: number;
  accountId: string;
  site: string;
  category: CardCategory | null;
  chat: string;
  summary: string;
  /**
   * "auto": tidak ada yang perlu ditanyakan. "same": sama dengan yang pernah
   * diizinkan. "once": diizinkan pengguna dari aplikasi. "site", "category",
   * "chat": riwayat dari 0.3.2 ke bawah.
   */
  matchedBy: "auto" | "same" | "once" | "site" | "category" | "chat" | "";
}

export interface VpnProfile {
  id: string;
  name: string;
  provider: string;
  endpointHost: string;
  endpointPort: number;
  /** true: rahasianya hilang atau rusak, jadi berkas .conf harus diimpor ulang. */
  needsReimport: boolean;
}

/** Pilihan pengguna. "auto" mengikuti lokasi profil VPN yang dipilih. */
export interface Isolation {
  timezoneMode: "auto" | "custom" | "system";
  /** Hanya dari TIMEZONES. */
  customTimezone: string;
  languageMode: "auto" | "custom" | "system";
  /** Hanya dari LANGUAGES. */
  customLanguage: string;
  /** "system" membagikan lokasi asli komputer, juga saat VPN menyala. */
  geolocation: "block" | "fake" | "system";
  /** Jangan ditampilkan sebagai saklar: WebRTC memang tidak ada di versi Linux. */
  blockWebrtc: boolean;
}

/** Yang benar-benar dilihat situs sekarang. */
export interface EffectiveIsolation {
  /** null: nilai asli komputer. */
  timezone: string | null;
  language: string | null;
  geolocation: "block" | "fake" | "system";
  latitude: number | null;
  longitude: number | null;
  sourceKind: "noProfile" | "profile" | "unknownPlace" | "custom" | "system";
  /** sourceKind dalam kalimat pendek. */
  source: string;
}

export type MediaKind = "microphone" | "camera";

export interface MediaPermission {
  accountId: string;
  host: string;
  kind: MediaKind;
  decision: "allow" | "block";
}

export interface MediaPermissionRequest {
  accountId: string;
  accountName: string;
  host: string;
  kind: MediaKind;
}

export interface Folder {
  id: string;
  name: string;
  collapsed: boolean;
}

export type ChatStatus = "" | "running" | "done" | "stuck";

export interface SavedChat {
  id: string;
  title: string;
  url: string;
  /** Kosong kalau akunnya sudah dihapus. */
  accountId: string;
  tags: string[];
  /** Dipilih pengguna sendiri. Kosong berarti belum diatur. */
  status: ChatStatus;
}

export interface Note {
  id: string;
  text: string;
  /** Detik Unix. */
  createdAt: number;
  updatedAt: number;
}

export interface Project {
  id: string;
  name: string;
  collapsed: boolean;
  chats: SavedChat[];
  /** Terlama dulu. */
  decisions: Note[];
}

/** Chat baru yang sedang ditunggu supaya bisa disimpan ke proyek. */
export interface NewChatTracking {
  projectId: string;
  accountId: string;
  title: string;
  projectName: string;
  accountName: string;
  /** Detik Unix. */
  expiresAt: number;
}

export interface NewSideChat {
  status: "captured" | "already-saved" | "timeout" | "error";
  projectId: string;
  chatId: string | null;
  title: string;
  projectName: string;
  accountName: string;
  /** Hanya saat status "error". */
  message: "project-gone" | "account-gone" | "account-sleeping" | "project-full" | "save-failed" | null;
}

export interface CleanUpReport {
  /** null kalau tidak bisa diukur. */
  beforeMb: number | null;
  afterMb: number | null;
  sleptAccounts: number;
}

export type Route = { kind: "direct" } | { kind: "vpn" };

export interface Snapshot {
  /** Urutan pembuatan. Diurus index.ts, UI tidak perlu memakainya. */
  revision: number;
  accounts: Account[];
  /** Akun di layar. Boleh sedang tidur: tampilkan layar "Bangunkan". */
  activeAccountId: string | null;
  /** 1 sampai 50. */
  maxAwakeAccounts: number;
  /** Saran nama akun baru, misalnya "Account 4". Dipakai juga kalau addAccount menerima nama kosong. */
  nextAccountName: string;
  folders: Folder[];
  projects: Project[];
  newChatTracking: NewChatTracking | null;
  profiles: VpnProfile[];
  selectedProfileId: string | null;
  route: Route;
  phase: Phase;
  /** Alamat yang dilihat situs. */
  publicIp: string | null;
  /** Alamat asli komputer, untuk dibandingkan. */
  directIp: string | null;
  /** Alasan VPN gagal, atau kabar sambung ulang saat "connecting". */
  message: string | null;
  isolation: Isolation;
  effectiveIsolation: EffectiveIsolation;
  mediaPermissions: MediaPermission[];
  /** Hanya dari akun yang izin otomatisnya menyala. */
  pendingAutoApprove: PendingCard[];
  /** Terlama dulu. Paling banyak 200 untuk semua akun. */
  autoApproveLog: ApproveLogEntry[];
  theme: string;
  uiLanguage: string | null;
  /** 0,5 sampai 1,5. Ukuran halaman Muse, bukan UI. */
  zoom: number;
  sidebarOpen: boolean;
  /** true: tampilkan layar kunci saja. Halaman Muse sudah disembunyikan kode inti. */
  locked: boolean;
  /** Password kunci sudah dipasang. */
  lockEnabled: boolean;
  /** 0: tidak mengunci sendiri. */
  autoLockMinutes: number;
  /** null: folder Unduhan bawaan komputer. */
  downloadDir: string | null;
  notificationsEnabled: boolean;
  /** Tombol tutup menyembunyikan jendela, bukan menutup aplikasi. */
  closeToTray: boolean;
  encryptionAvailable: boolean;
  warnings: string[];
  startupErrorFile: string | null;
  version: string;
}

export type AutoLockMinutes = 0 | 1 | 5 | 15 | 30 | 60;

export interface ExportReport {
  /** Lokasi berkasnya. */
  path: string;
  /** Rahasia VPN yang tidak terbaca, jadi tidak ikut. Biasanya 0. */
  skippedSecrets: number;
}

export interface BackupSummary {
  accounts: number;
  profiles: number;
  projects: number;
  /** Nama akun di komputer ini yang tidak ada di cadangan. Akan dihapus beserta loginnya. */
  removedAccounts: string[];
}

export interface AccountsExport {
  path: string;
  /** Jumlah akun di berkas. */
  accounts: number;
  /** Nama akun yang ikut tetapi sedang tidak login Muse. */
  withoutLogin: string[];
}

export interface AccountsFile {
  /** Waktu disimpan, detik. */
  savedAt: number;
  accounts: {
    index: number;
    name: string;
    email: string | null;
    /** ok = login masih berlaku menurut tanggalnya. */
    login: "ok" | "expired" | "none";
    /** Nama atau email yang sama sudah ada di aplikasi ini. */
    exists: boolean;
  }[];
}

export type NavAction = "back" | "forward" | "reload" | "home";

/** Kejadian dari kode inti dan isinya. */
export interface CoreEvents {
  "state-changed": Snapshot;
  toast: string;
  "refit-bounds": null;
  "new-side-chat": NewSideChat;
  "media-permission-request": MediaPermissionRequest;
}
