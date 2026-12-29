// Data contoh untuk mengerjakan UI di browser tanpa akun asli. Tidak ikut rilis.
// Pilih keadaan lewat alamat: ?contoh=kosong, ?contoh=banyak,
// ?contoh=vpn-tersambung, ?contoh=vpn-menyambung, ?contoh=vpn-gagal,
// ?contoh=mikrofon (permintaan izin datang setelah 2 detik), ?contoh=tanpa-enkripsi,
// ?contoh=izin (izin otomatis menyala, kartu menunggu, riwayat terisi),
// ?contoh=terkunci (password kunci: rahasia), ?contoh=penuh (batas akun berjalan penuh dan
// semuanya disematkan, jadi membangunkan akun gagal dengan "awake-limit").
// Tanpa itu: akun dengan status berbeda, dua folder, dan dua proyek.

import type {
  Account,
  ApproveLogEntry,
  CoreEvents,
  EffectiveIsolation,
  Folder,
  Isolation,
  MediaPermission,
  PendingCard,
  Project,
  SavedChat,
  Snapshot,
  VpnProfile,
} from "./types";

const now = () => Math.floor(Date.now() / 1000);
let nextId = 1;

function account(name: string, extra: Partial<Account> = {}): Account {
  const n = nextId++;
  return {
    id: `contoh-${n}`,
    name,
    colorIndex: (n - 1) % 10,
    email: null,
    emailAutofill: true,
    sleeping: false,
    pinned: false,
    folderId: null,
    lastUrl: "https://muse.ai/",
    lastActiveAt: now(),
    sessionStatus: "active",
    pageState: "ready",
    pageError: null,
    agentStatus: "idle",
    statusSince: now(),
    weeklyUsedPct: null,
    additionalMillions: null,
    usageSeenAt: null,
    autoApprove: { enabled: false, warned: false, allowed: [] },
    ...extra,
  };
}

const scene = new URLSearchParams(location.search).get("contoh");

const asleep = (hoursAgo: number): Partial<Account> => ({
  sleeping: true,
  pageState: null,
  agentStatus: "unknown",
  statusSince: null,
  lastActiveAt: now() - hoursAgo * 3600,
});

/** Akun "Kerja" di contoh=izin. */
const trusting = (): Partial<Account> =>
  scene === "izin"
    ? {
        agentStatus: "waiting-approval",
        autoApprove: {
          enabled: true,
          warned: true,
          allowed: [
            { id: "contoh-jaringan", label: "Allow Muse to join a WireGuard network?", ts: now() - 86400 },
          ],
        },
      }
    : {};

function sampleAccounts(): Account[] {
  if (scene === "kosong") return [];
  if (scene === "banyak") return Array.from({ length: 40 }, (_, i) =>
      account(`Akun ${i + 1}`, i < 5 ? {} : asleep(i)),
    );
  if (scene === "penuh")
    return Array.from({ length: 7 }, (_, i) =>
      account(`Akun ${i + 1}`, i < 5 ? { pinned: true } : asleep(i)),
    );
  return [
    account("Kerja", { agentStatus: "working", weeklyUsedPct: 38, usageSeenAt: now() - 1200, pinned: true, folderId: "folder-1", ...trusting() }),
    account("Toko", { agentStatus: "waiting-approval", weeklyUsedPct: 93, additionalMillions: 5, usageSeenAt: now() - 7200, folderId: "folder-1" }),
    account("Baru", { sessionStatus: "may-need-sign-in" }),
    account("Gagal", { pageState: "failed", pageError: "Could not connect to proxy" }),
    account("Berhenti", { pageState: "crashed", pageError: "Crashed" }),
    account("Nama akun yang sangat panjang untuk menguji pemotongan teks", {
      ...asleep(3),
      folderId: "folder-2",
    }),
    account("Kuliah", { ...asleep(30), weeklyUsedPct: 12, usageSeenAt: now() - 9 * 86400, folderId: "folder-2" }),
    account("Keluarga", { ...asleep(100), pinned: true }),
  ];
}

const sampleFolders: Folder[] = [
  { id: "folder-1", name: "Usaha", collapsed: false },
  { id: "folder-2", name: "Lain-lain", collapsed: false },
];

const newId = (kind: string) => `${kind}-${nextId++}`;

function chat(title: string, accountId: string, extra: Partial<SavedChat> = {}): SavedChat {
  const id = newId("chat");
  return {
    id,
    title,
    url: `https://muse.ai/thread/contoh-${id}`,
    accountId,
    tags: [],
    status: "",
    ...extra,
  };
}

function sampleProjects(list: Account[]): Project[] {
  const day = 86400;
  return [
    {
      id: "proyek-1",
      name: "Peluncuran toko",
      collapsed: false,
      chats: [
        chat("Riset harga", list[0].id, { status: "running", tags: ["penting", "riset"] }),
        chat("Teks halaman depan", list[1].id, { status: "done" }),
        chat("Foto produk", list[6].id, { status: "stuck", tags: ["desain"] }),
        chat("Chat dari akun yang sudah dihapus", ""),
      ],
      decisions: [
        {
          id: "catatan-1",
          text: "Mulai dari satu kota dulu.\nOngkirnya lebih mudah dihitung.",
          createdAt: now() - 3 * day,
          updatedAt: now() - day,
        },
      ],
    },
    { id: "proyek-2", name: "Skripsi", collapsed: true, chats: [], decisions: [] },
  ];
}

const accounts = sampleAccounts();

function nextName(list: { name: string }[]): string {
  let n = list.length + 1;
  while (list.some((a) => a.name.toLowerCase() === `account ${n}`)) n += 1;
  return `Account ${n}`;
}

function sampleCards(): PendingCard[] {
  if (scene !== "izin") return [];
  const chat = "/thread/contoh-chat-ini";
  const card = (summary: string, extra: Partial<PendingCard>): PendingCard => ({
    accountId: accounts[0].id,
    fingerprint: newId("kartu"),
    sites: [],
    category: null,
    chat,
    summary,
    text: summary,
    reason: "unclear",
    canAllow: false,
    firstSeen: now() - 90,
    ...extra,
  });
  return [
    card(
      "Allow Muse to join a Tailscale network in Tailscale? Approving it connects this device right away, after which Muse can reach the machines on that network. Allow Always allow Deny",
      { category: "device", reason: "network", canAllow: true },
    ),
    card("Allow Muse to delete 3 files? Allow Deny", { reason: "sensitive", canAllow: true }),
    card("Allow Muse to pay $12 on shop.example.com? Allow Deny", {
      sites: ["shop.example.com"],
      reason: "payment",
    }),
    card("Allow Muse to continue? Always allow Deny", { reason: "unclear" }),
  ];
}

function sampleLog(): ApproveLogEntry[] {
  if (scene !== "izin") return [];
  const entry = (minutesAgo: number, extra: Partial<ApproveLogEntry>): ApproveLogEntry => ({
    ts: now() - minutesAgo * 60,
    accountId: accounts[0].id,
    site: "",
    category: null,
    chat: "/thread/contoh-chat-lama",
    summary: "",
    matchedBy: "auto",
    ...extra,
  });
  return [
    entry(1500, { summary: "Allow Muse to continue the research? Allow Deny" }),
    entry(130, {
      summary: "Allow Muse to download the report? Allow Deny",
      category: "download",
      matchedBy: "same",
    }),
    entry(12, {
      summary: "Allow Muse to open wikipedia.org? Allow Deny",
      site: "wikipedia.org",
      category: "open-site",
      matchedBy: "auto",
    }),
  ];
}
const plain = scene === "kosong" || scene === "banyak" || scene === "penuh";
const vpn = scene?.startsWith("vpn-") || scene === "tanpa-enkripsi";
const DIRECT_IP = "203.0.113.10";
const VPN_IP = "198.51.100.24";

function profile(name: string, extra: Partial<VpnProfile> = {}): VpnProfile {
  return {
    id: newId("vpn"),
    name,
    provider: "WireGuard",
    endpointHost: "vpn.example.com",
    endpointPort: 51820,
    needsReimport: false,
    ...extra,
  };
}
const sampleProfiles = vpn
  ? [
      profile("SG - Singapura"),
      profile("JP - Tokyo"),
      profile("Kantor"),
      profile("Rusak", { needsReimport: true }),
    ]
  : [];
const state: Snapshot = {
  accounts,
  activeAccountId: accounts[0]?.id ?? null,
  maxAwakeAccounts: 5,
  nextAccountName: nextName(accounts),
  folders: plain ? [] : sampleFolders,
  projects: plain ? [] : sampleProjects(accounts),
  newChatTracking: null,
  profiles: sampleProfiles,
  selectedProfileId: sampleProfiles[0]?.id ?? null,
  route: { kind: scene?.startsWith("vpn-") ? "vpn" : "direct" },
  phase:
    scene === "vpn-gagal"
      ? "failed"
      : scene === "vpn-menyambung"
        ? "connecting"
        : scene === "vpn-tersambung"
          ? "connected"
          : "off",
  publicIp:
    scene === "vpn-tersambung" ? VPN_IP : scene?.startsWith("vpn-") ? null : DIRECT_IP,
  directIp: DIRECT_IP,
  message: scene === "vpn-gagal" ? "VPN tidak menjawab." : null,
  isolation: {
    timezoneMode: "auto",
    customTimezone: "Asia/Singapore",
    languageMode: "auto",
    customLanguage: "en-SG",
    geolocation: "block",
    blockWebrtc: true,
  },
  effectiveIsolation: {} as EffectiveIsolation, // diisi effective()
  mediaPermissions:
    plain || !accounts.length
      ? []
      : [
          { accountId: accounts[0].id, host: "muse.ai", kind: "microphone", decision: "allow" },
          { accountId: accounts[1].id, host: "muse.ai", kind: "camera", decision: "block" },
        ],
  pendingAutoApprove: sampleCards(),
  autoApproveLog: sampleLog(),
  theme: "auto",
  uiLanguage: "id",
  zoom: 1,
  sidebarOpen: true,
  locked: scene === "terkunci",
  lockEnabled: scene === "terkunci",
  autoLockMinutes: scene === "terkunci" ? 5 : 0,
  downloadDir: null,
  notificationsEnabled: true,
  closeToTray: false,
  encryptionAvailable: scene !== "tanpa-enkripsi",
  warnings: [],
  startupErrorFile: null,
  revision: 0,
  version: "contoh",
};

// Password contoh, supaya password benar dan salah bisa dicoba.
let lockPassword = "rahasia";
let wrongTries = 0;
let waitUntil = 0;

const listeners = new Map<string, Set<(payload: never) => void>>();

export function sampleListen<K extends keyof CoreEvents>(
  event: K,
  handler: (payload: CoreEvents[K]) => void,
): () => void {
  const set = listeners.get(event) ?? new Set();
  listeners.set(event, set);
  set.add(handler as (payload: never) => void);
  return () => set.delete(handler as (payload: never) => void);
}

function tell<K extends keyof CoreEvents>(event: K, payload: CoreEvents[K]): void {
  listeners.get(event)?.forEach((handler) => handler(payload as never));
}

/** Aturan yang sama dengan src-tauri/src/isolation.rs, untuk tiga nama contoh saja. */
function effective(): EffectiveIsolation {
  const want = state.isolation;
  const chosen = state.profiles.find((p) => p.id === state.selectedProfileId);
  const place = !chosen
    ? null
    : /^(SG|JP)\b/.test(chosen.name)
      ? chosen.name.startsWith("SG")
        ? { timezone: "Asia/Singapore", language: "en-SG" }
        : { timezone: "Asia/Tokyo", language: "ja-JP" }
      : { timezone: "UTC", language: "en-US" };
  const pick = (mode: string, own: string, auto: string | undefined) =>
    mode === "system" ? null : mode === "custom" ? own : (auto ?? null);
  const timezone = pick(want.timezoneMode, want.customTimezone, place?.timezone);
  const language = pick(want.languageMode, want.customLanguage, place?.language);
  const fake = want.geolocation === "fake" && timezone !== null && timezone !== "UTC";
  const [sourceKind, source]: [EffectiveIsolation["sourceKind"], string] =
    want.timezoneMode === "custom" || want.languageMode === "custom"
      ? ["custom", "Diatur sendiri"]
      : want.timezoneMode === "system" && want.languageMode === "system"
        ? ["system", "Nilai asli komputer"]
        : !chosen
          ? ["noProfile", "Nilai asli komputer"]
          : place?.timezone === "UTC"
            ? ["unknownPlace", "Lokasi profil tidak dikenali"]
            : ["profile", `Mengikuti ${chosen.name}`];
  return {
    timezone,
    language,
    geolocation: fake || want.geolocation === "system" ? want.geolocation : "block",
    latitude: fake ? 1.35 : null,
    longitude: fake ? 103.82 : null,
    sourceKind,
    source,
  };
}
state.effectiveIsolation = effective();

/** Contoh: tersambung setelah 2,5 detik, kecuali profil "Kantor". */
function connect(): void {
  const chosen = state.profiles.find((p) => p.id === state.selectedProfileId);
  state.route = { kind: "vpn" };
  state.phase = "connecting";
  state.publicIp = null;
  state.message = null;
  setTimeout(() => {
    if (state.phase !== "connecting" || chosen?.id !== state.selectedProfileId) return;
    const works = chosen && !chosen.needsReimport && chosen.name !== "Kantor";
    state.phase = works ? "connected" : "failed";
    state.publicIp = works ? VPN_IP : null;
    state.message = works
      ? null
      : chosen
        ? "VPN tidak menjawab."
        : "Belum ada profil VPN yang dipilih.";
    changed();
  }, 2500);
}

function importSample(name: unknown, profileId: unknown, path = ""): Snapshot {
  const again = profileId ? item(state.profiles, profileId) : null;
  const target = again ?? profile(String(name).trim() || path.split("/").pop()?.replace(/\.conf$/i, "") || "Profil VPN");
  if (again) again.needsReimport = false;
  else state.profiles.push(target);
  state.selectedProfileId = target.id;
  if (state.route.kind === "vpn") connect();
  return changed();
}

if (scene === "mikrofon")
  setTimeout(() => {
    const { id, name } = accounts[0];
    tell("media-permission-request", {
      accountId: id,
      accountName: name,
      host: "muse.ai",
      kind: "microphone",
    });
  }, 2000);

function changed(): Snapshot {
  state.effectiveIsolation = effective();
  state.nextAccountName = nextName(state.accounts);
  tell("state-changed", structuredClone(state));
  return structuredClone(state);
}

function load(target: Account): void {
  target.pageState = "loading";
  target.pageError = null;
  setTimeout(() => {
    if (target.pageState !== "loading") return;
    target.pageState = "ready";
    changed();
  }, 1500);
}

function find(id: unknown): Account {
  const found = state.accounts.find((a) => a.id === id);
  if (!found) throw "Akun itu sudah tidak ada.";
  return found;
}

/** Aturan batas yang sama dengan src-tauri/src/awake.rs. */
function sleepExtra(room: number, keep: string | null): Account[] {
  const awake = state.accounts.filter((a) => !a.sleeping);
  const extra = awake.length + room - state.maxAwakeAccounts;
  const tired = awake
    .filter(
      (a) =>
        !a.pinned &&
        a.id !== keep &&
        a.agentStatus !== "working" &&
        a.agentStatus !== "waiting-approval",
    )
    .sort(
      (a, b) =>
        Number(a.id === state.activeAccountId) - Number(b.id === state.activeAccountId) ||
        (a.lastActiveAt ?? 0) - (b.lastActiveAt ?? 0),
    );
  if (room && tired.length < extra) throw "awake-limit";
  const chosen = tired.slice(0, Math.max(0, extra));
  chosen.forEach((a) => Object.assign(a, asleep(0), { lastActiveAt: a.lastActiveAt }));
  if (chosen.length) {
    const who = chosen.length === 1 ? chosen[0].name : `${chosen.length} akun`;
    tell("toast", `${who} ditidurkan. Paling banyak ${state.maxAwakeAccounts} akun berjalan bersamaan.`);
  }
  return chosen;
}

function open(target: Account): void {
  if (target.sleeping) {
    sleepExtra(1, target.id);
    target.sleeping = false;
    load(target);
  }
  target.lastActiveAt = now();
  state.activeAccountId = target.id;
}

function item<T extends { id: string }>(list: T[], id: unknown): T {
  const found = list.find((x) => x.id === id);
  if (!found) throw "Itu sudah tidak ada.";
  return found;
}

function move<T extends { id: string }>(list: T[], id: unknown, to: unknown): void {
  const moved = item(list, id);
  list.splice(list.indexOf(moved), 1);
  list.splice(Number(to), 0, moved);
}

function text(value: unknown): string {
  const clean = String(value).trim();
  if (!clean) throw "Isi dulu.";
  return clean;
}

function link(value: unknown): string {
  if (!String(value).startsWith("https://muse.ai/"))
    throw "Hanya alamat https://muse.ai yang bisa disimpan.";
  return String(value);
}

export function sampleInvoke(command: string, args: Record<string, unknown>): unknown {
  switch (command) {
    case "get_snapshot":
      return structuredClone(state);
    case "set_view_bounds":
    case "set_modal_open":
      return undefined;
    case "set_sidebar_open":
      state.sidebarOpen = args.open === true;
      return changed();
    case "add_account": {
      sleepExtra(1, null);
      const added = account(String(args.name).trim() || nextName(state.accounts), {
        lastUrl: null,
        sessionStatus: "never-opened",
      });
      state.accounts.push(added);
      state.activeAccountId = added.id;
      load(added);
      return changed();
    }
    case "switch_account":
      open(find(args.accountId));
      return changed();
    case "view_account": {
      const target = find(args.accountId);
      if (target.sleeping) state.activeAccountId = target.id;
      else open(target);
      return changed();
    }
    case "set_account_sleeping": {
      const target = find(args.accountId);
      if (args.sleeping !== true) {
        open(target);
        return changed();
      }
      Object.assign(target, asleep(0));
      if (state.activeAccountId === target.id)
        state.activeAccountId = state.accounts.find((a) => !a.sleeping)?.id ?? target.id;
      return changed();
    }
    case "set_max_awake_accounts": {
      const count = Number(args.count);
      if (!(count >= 1 && count <= 50)) throw "Batas akun berjalan harus antara 1 dan 50.";
      state.maxAwakeAccounts = count;
      sleepExtra(0, state.activeAccountId);
      return changed();
    }
    case "clean_up": {
      const slept = state.accounts.filter((a) => !a.sleeping && a.id !== state.activeAccountId);
      slept.forEach((a) => Object.assign(a, asleep(0)));
      changed();
      return { beforeMb: 700 + slept.length * 360, afterMb: 700, sleptAccounts: slept.length };
    }
    case "set_account_pinned":
      find(args.accountId).pinned = args.pinned === true;
      return changed();
    case "create_folder":
      state.folders.push({ id: newId("folder"), name: text(args.name), collapsed: false });
      return changed();
    case "rename_folder":
      item(state.folders, args.folderId).name = text(args.name);
      return changed();
    case "delete_folder": {
      const gone = item(state.folders, args.folderId);
      state.folders = state.folders.filter((f) => f !== gone);
      state.accounts.forEach((a) => {
        if (a.folderId === gone.id) a.folderId = null;
      });
      return changed();
    }
    case "set_folder_collapsed":
      item(state.folders, args.folderId).collapsed = args.collapsed === true;
      return changed();
    case "move_folder":
      move(state.folders, args.folderId, args.toIndex);
      return changed();
    case "move_account_to_folder":
      if (args.folderId !== null) item(state.folders, args.folderId);
      find(args.accountId).folderId = args.folderId as string | null;
      return changed();
    case "create_project":
      state.projects.push({
        id: newId("proyek"),
        name: text(args.name),
        collapsed: false,
        chats: [],
        decisions: [],
      });
      return changed();
    case "rename_project":
      item(state.projects, args.projectId).name = text(args.name);
      return changed();
    case "delete_project": {
      const gone = item(state.projects, args.projectId);
      state.projects = state.projects.filter((p) => p !== gone);
      return changed();
    }
    case "set_project_collapsed":
      item(state.projects, args.projectId).collapsed = args.collapsed === true;
      return changed();
    case "move_project":
      move(state.projects, args.projectId, args.toIndex);
      return changed();
    case "add_saved_chat":
      item(state.projects, args.projectId).chats.push(
        chat(text(args.title), find(args.accountId).id, { url: link(args.url) }),
      );
      return changed();
    case "save_current_chat": {
      const active = find(state.activeAccountId);
      if (active.sleeping) throw "Akun ini sedang tidur. Bangunkan dan buka chatnya dulu.";
      item(state.projects, args.projectId).chats.push(chat(text(args.title), active.id));
      return changed();
    }
    case "update_saved_chat":
      Object.assign(item(item(state.projects, args.projectId).chats, args.chatId), {
        title: text(args.title),
        url: link(args.url),
        accountId: find(args.accountId).id,
      });
      return changed();
    case "delete_saved_chat": {
      const project = item(state.projects, args.projectId);
      const gone = item(project.chats, args.chatId);
      project.chats = project.chats.filter((c) => c !== gone);
      return changed();
    }
    case "move_saved_chat": {
      const from = item(state.projects, args.fromProjectId);
      const to = item(state.projects, args.toProjectId);
      const moved = item(from.chats, args.chatId);
      from.chats.splice(from.chats.indexOf(moved), 1);
      to.chats.splice(Number(args.toIndex), 0, moved);
      return changed();
    }
    case "open_saved_chat": {
      const target = item(item(state.projects, args.projectId).chats, args.chatId);
      if (!target.accountId) throw "Akun untuk chat ini sudah tidak ada. Ubah chatnya untuk memilih akun lain, atau hapus.";
      open(find(target.accountId));
      load(find(target.accountId));
      return changed();
    }
    case "start_new_side_chat": {
      if (state.newChatTracking) throw "Masih ada chat baru yang ditunggu. Selesaikan atau batalkan dulu.";
      const project = item(state.projects, args.projectId);
      const owner = find(args.accountId);
      const tracking = {
        projectId: project.id,
        accountId: owner.id,
        title: text(args.title),
        projectName: project.name,
        accountName: owner.name,
        expiresAt: now() + 600,
      };
      open(owner);
      load(owner);
      state.newChatTracking = tracking;
      // Contoh: chat dianggap jadi setelah 6 detik.
      setTimeout(() => {
        if (state.newChatTracking !== tracking) return;
        state.newChatTracking = null;
        const { accountId, expiresAt: _, ...rest } = tracking;
        const saved = chat(tracking.title, accountId);
        state.projects.find((p) => p.id === tracking.projectId)?.chats.push(saved);
        tell("new-side-chat", { ...rest, status: "captured", chatId: saved.id, message: null });
        changed();
      }, 6000);
      return changed();
    }
    case "cancel_new_side_chat":
      state.newChatTracking = null;
      return changed();
    case "add_chat_tag": {
      const target = item(item(state.projects, args.projectId).chats, args.chatId);
      const tag = text(args.tag);
      if (target.tags.some((t) => t.toLowerCase() === tag.toLowerCase()))
        throw "Chat ini sudah punya label itu.";
      target.tags.push(tag);
      return changed();
    }
    case "remove_chat_tag": {
      const target = item(item(state.projects, args.projectId).chats, args.chatId);
      target.tags = target.tags.filter((t) => t !== args.tag);
      return changed();
    }
    case "set_chat_status":
      item(item(state.projects, args.projectId).chats, args.chatId).status =
        args.status as SavedChat["status"];
      return changed();
    case "add_decision_note":
      item(state.projects, args.projectId).decisions.push({
        id: newId("catatan"),
        text: text(args.text),
        createdAt: now(),
        updatedAt: now(),
      });
      return changed();
    case "update_decision_note": {
      const note = item(item(state.projects, args.projectId).decisions, args.noteId);
      note.text = text(args.text);
      note.updatedAt = now();
      return changed();
    }
    case "delete_decision_note": {
      const project = item(state.projects, args.projectId);
      const gone = item(project.decisions, args.noteId);
      project.decisions = project.decisions.filter((n) => n !== gone);
      return changed();
    }
    case "restore_organize": {
      state.folders = structuredClone(args.folders) as Folder[];
      state.projects = structuredClone(args.projects) as Project[];
      for (const [id, folderId] of args.accountFolders as [string, string | null][]) {
        const target = state.accounts.find((a) => a.id === id);
        if (target) target.folderId = folderId;
      }
      return changed();
    }
    case "rename_account":
      find(args.accountId).name = String(args.name);
      return changed();
    case "delete_account": {
      const gone = find(args.accountId);
      state.accounts = state.accounts.filter((a) => a !== gone);
      if (state.activeAccountId === gone.id) state.activeAccountId = state.accounts[0]?.id ?? null;
      return changed();
    }
    case "nav_action":
      if (!state.activeAccountId) throw "Belum ada akun yang dipilih.";
      load(find(state.activeAccountId));
      changed();
      return undefined;
    case "retry_account_page":
      load(find(args.accountId));
      return changed();
    case "set_auto_approve": {
      const { id, autoApprove } = find(args.accountId);
      if (args.enabled === true && !autoApprove.warned && args.acknowledgeWarning !== true)
        throw "auto-approve-warning-required";
      if (args.acknowledgeWarning === true) autoApprove.warned = true;
      autoApprove.enabled = args.enabled === true;
      if (!autoApprove.enabled)
        state.pendingAutoApprove = state.pendingAutoApprove.filter((c) => c.accountId !== id);
      else if (id === accounts[0].id && !state.pendingAutoApprove.some((c) => c.accountId === id))
        // Seperti aslinya: kartu baru terbaca sesaat setelah fitur menyala.
        setTimeout(() => {
          state.pendingAutoApprove.push(...sampleCards());
          changed();
        }, 700);
      return changed();
    }
    case "allow_card": {
      const c = state.pendingAutoApprove.find(
        (p) => p.accountId === args.accountId && p.fingerprint === args.fingerprint,
      );
      if (!c || !c.canAllow || c.text !== args.text)
        throw "Kartunya sudah berubah atau hilang, jadi tidak ditekan. Periksa di halaman Muse.";
      state.pendingAutoApprove = state.pendingAutoApprove.filter((p) => p !== c);
      state.autoApproveLog.push({
        ts: now(),
        accountId: c.accountId,
        site: c.sites[0] ?? "",
        category: c.category,
        chat: c.chat,
        summary: c.summary,
        matchedBy: "once",
      });
      find(args.accountId).autoApprove.allowed.push({ id: newId("izin"), label: c.summary, ts: now() });
      return changed();
    }
    case "forget_allowed_card": {
      const { autoApprove } = find(args.accountId);
      autoApprove.allowed = autoApprove.allowed.filter((a) => a.id !== args.id);
      return changed();
    }
    case "clear_auto_approve_log":
      state.autoApproveLog = state.autoApproveLog.filter((e) => e.accountId !== args.accountId);
      return changed();
    case "set_route":
      if ((args.pref as Snapshot["route"]).kind === "vpn") connect();
      else Object.assign(state, { route: args.pref, phase: "off", publicIp: DIRECT_IP, message: null });
      return changed();
    case "retry_route":
      connect();
      return changed();
    case "check_ip":
      return changed();
    case "pick_conf_file":
      return "/home/contoh/JP - Baru.conf";
    case "import_profile":
      return importSample(args.name, args.profileId, String(args.path));
    case "import_profile_text":
      if (!String(args.text).includes("[Interface]"))
        throw "Berkas ini harus punya tepat satu bagian [Interface]. Pastikan ini berkas .conf WireGuard.";
      return importSample(args.name, args.profileId);
    case "select_profile":
      state.selectedProfileId = item(state.profiles, args.profileId).id;
      if (state.route.kind === "vpn") connect();
      return changed();
    case "rename_profile":
      item(state.profiles, args.profileId).name = text(args.name);
      return changed();
    case "delete_profile": {
      const gone = item(state.profiles, args.profileId);
      state.profiles = state.profiles.filter((p) => p !== gone);
      if (state.selectedProfileId === gone.id) {
        state.selectedProfileId = state.profiles[0]?.id ?? null;
        if (state.route.kind === "vpn") connect();
      }
      return changed();
    }
    case "open_leak_test":
      if (state.phase === "connecting" || state.phase === "failed")
        throw "VPN belum tersambung, jadi halaman uji juga ikut diblokir. Sambungkan atau matikan VPN dulu.";
      tell("toast", "Uji kebocoran dibuka di halaman akun ini. Tekan Kembali untuk kembali ke Muse.");
      return changed();
    case "set_isolation":
      state.isolation = structuredClone(args.settings) as Isolation;
      return changed();
    case "set_media_permission":
    case "revoke_media_permission": {
      const { accountId, host, kind, decision } = args as unknown as Omit<
        MediaPermission,
        "decision"
      > & { decision?: string };
      state.mediaPermissions = state.mediaPermissions.filter(
        (m) => m.accountId !== accountId || m.host !== host || m.kind !== kind,
      );
      if (decision === "always" || decision === "block")
        state.mediaPermissions.push({
          accountId,
          host,
          kind,
          decision: decision === "always" ? "allow" : "block",
        });
      return changed();
    }
    case "pick_download_dir":
      return "/home/contoh/Muse";
    case "set_download_dir":
      state.downloadDir = args.path as string | null;
      return changed();
    case "set_notification_settings":
      state.notificationsEnabled = args.enabled === true;
      return changed();
    case "set_zoom":
      state.zoom = Math.min(1.5, Math.max(0.5, Number(args.zoom)));
      return changed();
    case "set_app_settings":
      state.closeToTray = args.closeToTray === true;
      state.autoLockMinutes = Number(args.autoLockMinutes);
      return changed();
    case "set_lock_password": {
      if (state.lockEnabled && args.currentPassword !== lockPassword)
        throw "Password kunci yang sekarang salah.";
      if (args.newPassword !== null) {
        if (String(args.newPassword).length < 6)
          throw "Password kunci paling sedikit 6 huruf atau angka.";
        lockPassword = String(args.newPassword);
      } else state.autoLockMinutes = 0;
      state.lockEnabled = args.newPassword !== null;
      return changed();
    }
    case "lock_now":
      state.locked = state.lockEnabled;
      return changed();
    case "unlock_app": {
      if (now() < waitUntil) throw `Tunggu ${waitUntil - now()} detik sebelum mencoba lagi.`;
      if (args.password !== lockPassword) {
        const delay = Math.min(60, 2 ** wrongTries++);
        waitUntil = now() + delay;
        throw `Password salah. Coba lagi dalam ${delay} detik.`;
      }
      wrongTries = 0;
      state.locked = false;
      return changed();
    }
    case "reset_app_data": {
      const fresh = account("Account 1", { lastUrl: null, sessionStatus: "never-opened" });
      Object.assign(state, {
        accounts: [fresh],
        activeAccountId: fresh.id,
        folders: [],
        projects: [],
        profiles: [],
        selectedProfileId: null,
        mediaPermissions: [],
        pendingAutoApprove: [],
        autoApproveLog: [],
        route: { kind: "direct" },
        phase: "off",
        locked: false,
        lockEnabled: false,
        autoLockMinutes: 0,
        downloadDir: null,
        zoom: 1,
        maxAwakeAccounts: 5,
      });
      return changed();
    }
    case "export_backup":
      if (String(args.password).length < 8)
        throw "Password cadangan paling sedikit 8 huruf atau angka.";
      return { path: "/home/contoh/cadangan-muse-all-in-one.json", skippedSecrets: 0 };
    case "pick_backup_file":
      return "/home/contoh/cadangan-muse-all-in-one.json";
    // Contoh: password "salah" gagal, yang lain membuka cadangan tanpa akun terakhir.
    case "read_backup":
      if (args.password === "salah") throw "Cadangan tidak bisa dibuka. Password salah atau berkasnya rusak.";
      return {
        accounts: Math.max(1, state.accounts.length - 1),
        profiles: state.profiles.length,
        projects: state.projects.length,
        removedAccounts: state.accounts.slice(1).slice(-1).map((a) => a.name),
      };
    case "export_accounts": {
      const ids = args.accountIds as string[];
      if (!ids.length) throw "Pilih paling sedikit satu akun.";
      if (String(args.password).length < 10)
        throw "Password berkas paling sedikit 10 huruf atau angka.";
      return {
        path: "/home/contoh/akun-muse-all-in-one.json",
        accounts: ids.length,
        withoutLogin: ids.length > 1 ? [find(ids[ids.length - 1]).name] : [],
      };
    }
    case "pick_accounts_file":
      return "/home/contoh/akun-muse-all-in-one.json";
    // Contoh: password "salah" gagal, yang lain membuka berkas berisi tiga akun.
    case "read_accounts_file":
      if (args.password === "salah")
        throw "Berkas tidak bisa dibuka. Password salah atau berkasnya rusak.";
      return {
        savedAt: Math.floor(Date.now() / 1000) - 3 * 86400,
        accounts: [
          { index: 0, name: state.accounts[0].name, email: state.accounts[0].email, login: "ok", exists: true },
          { index: 1, name: "Riset laptop", email: "riset@contoh.id", login: "ok", exists: false },
          { index: 2, name: "Akun lama", email: null, login: "expired", exists: false },
        ],
      };
    case "import_accounts":
      for (const index of args.indexes as number[]) {
        const name = [`${state.accounts[0].name} (cadangan)`, "Riset laptop", "Akun lama"][index];
        state.accounts.push(account(name, { sleeping: true, lastUrl: null }));
      }
      return changed();
    case "import_backup":
      if (state.accounts.length > 1) state.accounts = state.accounts.slice(0, -1);
      if (!state.accounts.some((a) => a.id === state.activeAccountId))
        state.activeAccountId = state.accounts[0].id;
      return changed();
    default:
      throw `Belum ada contoh untuk ${command}.`;
  }
}
