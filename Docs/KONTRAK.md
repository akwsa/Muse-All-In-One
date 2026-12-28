# Kontrak kode inti dan UI

Versi 0.5 · 26 Des 2026 · Pemilik: KEPALA RUMAH · Pemakai: TERWOK

**[ADA]** sudah ada di Muse Deck v0.5.0. **[BARU]** harus dibuat dulu, nama dan bentuknya masih bisa berubah.

## 1. Aturan pakai

- UI mengimpor dari `src/api` [ADA], tidak memanggil `invoke` langsung. Nama fungsinya camelCase: `add_account` menjadi `addAccount`. Isinya fungsi tahap 2 sampai 5; sisanya ditambah saat tahapnya mulai.
- Tanpa akun asli: `npm run dev`, lalu buka `http://localhost:1420`. Data contoh dipakai otomatis. Keadaan lain: `?contoh=kosong`, `banyak`, `vpn-tersambung`, `vpn-menyambung`, `vpn-gagal`, `mikrofon`, `tanpa-enkripsi`, `izin`, `penuh` (membangunkan akun gagal dengan `awake-limit`).
- Hampir semua fungsi mengembalikan `Snapshot` lengkap. Gambar ulang UI dari situ, jangan menyimpan salinan status sendiri.
- Fungsi yang gagal melempar teks. Untuk tahap 4 teksnya sudah berbahasa Indonesia dan boleh tampil langsung. Teks teknis lain masuk "Lihat detail".
- Saat mulai: panggil `get_snapshot`, pasang pendengar kejadian, lalu kirim ukuran area halaman.
- UI tidak pernah meminta password atau OTP Muse.

## 2. Halaman Muse berada di atas UI

Halaman akun adalah lapisan terpisah yang selalu menutupi UI di areanya.

| Fungsi | Kapan dipakai |
| --- | --- |
| `set_view_bounds(x, y, width, height)` [ADA] | Setiap area halaman berubah. Satuan piksel CSS, dihitung dari pojok kiri atas jendela |
| `set_modal_open(open)` [ADA] | `true` sebelum dialog tampil: semua halaman Muse disembunyikan dan jendela login ditutup. `false` setelahnya |
| `set_sidebar_open(open)` [ADA] | Menyimpan keadaan panel daftar |

- Kode inti menjaga 48px teratas untuk header dan tidak menyisakan bilah bawah [ADA]. Jendela minimum 900×600 [ADA].
- Halaman akun disembunyikan sampai isinya mulai tampil, dan saat gagal atau berhenti [ADA]. Jadi gambar layar memuat dan error di area halaman, tanpa `set_modal_open`.
- Saat jendela berubah ukuran, kejadian `refit-bounds` datang. Ukur ulang, lalu panggil `set_view_bounds`.
- Jangan membuka dialog saat pengguna sedang login di jendela tambahan, karena jendela itu akan tertutup.

## 3. Kejadian dari kode inti

| Kejadian | Isi |
| --- | --- |
| `state-changed` | `Snapshot` |
| `toast` | teks |
| `refit-bounds` | tanpa isi yang perlu dibaca |
| `media-permission-request` | `{ accountId, accountName, host, kind: "microphone" \| "camera" }` |
| `new-side-chat` | `{ status, projectId, chatId, title, projectName, accountName, message }`; status: `captured`, `already-saved`, `timeout`, `error` |
| `notification-sound` | tanpa isi yang perlu dibaca |

Semuanya [ADA]. `room-notification-open` tidak dipakai.

## 4. Data

```ts
interface Snapshot {
  revision: number;               // urutan pembuatan, diurus src/api: UI selalu menerima yang terbaru
  // akun
  accounts: Account[];              // urutan ditambahkan; UI yang menaruh sematan di atas
  activeAccountId: string | null;   // akun di layar; boleh sedang tidur
  maxAwakeAccounts: number;         // 1-50, bawaan 5
  nextAccountName: string;          // saran nama akun baru, misalnya "Account 4" (0.3.3)
  folders: Folder[];
  projects: Project[];
  newChatTracking: NewChatTracking | null; // pencatatan chat baru yang sedang berjalan
  // VPN
  profiles: VpnProfile[];
  selectedProfileId: string | null;
  route: { kind: "direct" } | { kind: "vpn" };
  phase: "off" | "connecting" | "connected" | "failed";
  publicIp: string | null;          // yang dilihat situs
  directIp: string | null;          // alamat asli, untuk dibandingkan
  message: string | null;           // alasan gagal, atau kabar sambung ulang saat connecting
  // privasi
  isolation: Isolation;
  effectiveIsolation: EffectiveIsolation; // nilai yang benar-benar dilihat situs
  mediaPermissions: { accountId: string; host: string; kind: "microphone" | "camera"; decision: "allow" | "block" }[];
  // izin otomatis
  pendingAutoApprove: PendingCard[]; // hanya akun yang izin otomatisnya menyala
  autoApproveLog: ApproveLogEntry[];  // terlama dulu, paling banyak 200 untuk semua akun
  // aplikasi
  locked: boolean; lockEnabled: boolean; autoLockMinutes: number;
  theme: string; uiLanguage: string | null; zoom: number; sidebarOpen: boolean;
  closeToTray: boolean;
  downloadDir: string | null;
  notificationsEnabled: boolean; notificationSound: boolean;
  encryptionAvailable: boolean;     // false: tampilkan peringatan, rahasia tidak terenkripsi
  warnings: string[]; startupErrorFile: string | null;
  activity: { ts: number; kind: string; accountId: string | null; detail: string }[];
  version: string;
}

interface Account {
  id: string; name: string;
  colorIndex: number;               // 0-9, berulang setelah akun ke-10
  email: string | null; emailAutofill: boolean;
  sleeping: boolean; pinned: boolean; folderId: string | null;
  lastUrl: string | null; lastActiveAt: number | null;       // detik Unix
  sessionStatus: "never-opened" | "may-need-sign-in" | "active";
  pageState: "loading" | "ready" | "failed" | "crashed" | null; // null saat tidur
  pageError: string | null;         // untuk "Lihat detail"
  agentStatus: "idle" | "working" | "done" | "stuck" | "waiting-approval" | "unknown";
  statusSince: number | null;
  weeklyUsedPct: number | null;     // yang TERPAKAI; sisa = 100 - nilai
  additionalMillions: number | null;
  usageSeenAt: number | null;       // kapan angka token terakhir dibaca, detik Unix
  autoApprove: {
    enabled: boolean; warned: boolean;
    allowed: { id: string; label: string; ts: number }[]; // pernah diizinkan dari aplikasi, paling banyak 100
  };
}

interface Folder { id: string; name: string; collapsed: boolean }
interface Project { id: string; name: string; collapsed: boolean; chats: SavedChat[]; decisions: Note[] }
interface SavedChat { id: string; title: string; url: string; accountId: string; tags: string[]; status: string } // accountId kosong: akunnya sudah dihapus
interface NewChatTracking { projectId: string; accountId: string; title: string; projectName: string; accountName: string; expiresAt: number }
interface Note { id: string; text: string; createdAt: number; updatedAt: number }

interface VpnProfile {
  id: string; name: string; provider: string;
  endpointHost: string; endpointPort: number; needsReimport: boolean;
}
interface Isolation {
  timezoneMode: "auto" | "custom" | "system"; customTimezone: string;
  languageMode: "auto" | "custom" | "system"; customLanguage: string;
  geolocation: "block" | "fake" | "system"; blockWebrtc: boolean;
}
interface EffectiveIsolation {
  timezone: string | null; language: string | null;          // null: nilai asli komputer
  geolocation: "block" | "fake" | "system"; latitude: number | null; longitude: number | null;
  sourceKind: "noProfile" | "profile" | "unknownPlace" | "custom" | "system"; source: string;
}
interface PendingCard {
  accountId: string; fingerprint: string; sites: string[]; category: CardCategory | null;
  chat: string; summary: string; firstSeen: number;
  text: string;                                          // selengkapnya, sampai 2000 huruf
  reason: "payment" | "sensitive" | "network" | "unclear"; // kenapa ditanyakan
  canAllow: boolean;                                     // false: hanya bisa dijawab di halaman Muse
}
interface ApproveLogEntry {
  ts: number; accountId: string; site: string; category: CardCategory | null;
  chat: string; summary: string; matchedBy: "auto" | "same" | "once" | "site" | "category" | "chat" | "";
}
type CardCategory = "open-site" | "download" | "send-email" | "send-message" | "post" | "upload" | "connector" | "device";
```

**Cara membaca status**

- `sessionStatus` adalah perkiraan dari alamat halaman. "Perlu login" hanya untuk `may-need-sign-in`; jangan menulis "sudah login" sebagai kepastian.
- `pageState`: `loading` juga muncul saat halaman yang sudah tampil dimuat ulang; halamannya tetap terlihat. Selama VPN belum tersambung nilainya bisa `failed`, jadi layar VPN didahulukan.
- `agentStatus` juga perkiraan. `stuck` berarti lebih dari 30 menit tanpa perubahan, jadi tulis "mungkin macet".
- `weeklyUsedPct: null` berarti belum diketahui. Sembunyikan, jangan tulis 0%.
- Angka token hanya dibaca saat pengguna membuka Settings › Usage di halaman Muse akun itu; aplikasi tidak membukanya sendiri dan tidak menebak. Jadi tampilkan umurnya dari `usageSeenAt`, dan setelah 7 hari tandai sebagai angka lama karena jatah mingguan sudah berganti.

## 5. Fungsi

Semua [ADA] dan mengembalikan `Snapshot`, kecuali ditulis lain.

### Akun (tahap 2)

| Fungsi | Catatan |
| --- | --- |
| `add_account(name)` | Langsung menjadi akun aktif. Nama kosong memakai `nextAccountName`. Bisa gagal dengan `awake-limit` |
| `switch_account(accountId)` | Akun tidur ikut dibangunkan. Bisa gagal dengan `awake-limit` |
| `rename_account(accountId, name)` | |
| `delete_account(accountId)` | Data login di komputer ikut terhapus. UI wajib konfirmasi |
| `clear_account_data(accountId)` | Menghapus login, akun tetap ada. UI wajib konfirmasi |
| `set_account_email(accountId, email, autofill)` | Isi email otomatis di halaman login. Bukan password |
| `nav_action(action)` | `back`, `forward`, `reload`, `home` untuk akun aktif. Tanpa hasil |
| `retry_account_page(accountId)` | Untuk layar gagal, berhenti, atau terlalu lama memuat. Akun tidur ditolak |
| `set_account_color(accountId, colorIndex)` [BARU] | Hanya dibuat kalau subri mau warna bisa diganti |

### Tidur, sematan, folder (tahap 3)

| Fungsi | Catatan |
| --- | --- |
| `view_account(accountId)` | Menampilkan akun tanpa membangunkannya. Dipakai untuk klik di daftar akun |
| `set_account_sleeping(accountId, sleeping)` | Menidurkan akun aktif memindahkan layar ke akun bangun berikutnya |
| `set_max_awake_accounts(count)` | 1 sampai 50. Menurunkan batas bisa langsung menidurkan akun |
| `clean_up()` | Menidurkan semua akun selain yang aktif. Hasil: `{ beforeMb, afterMb, sleptAccounts }` |
| `set_account_pinned(accountId, pinned)` | |
| `create_folder(name)`, `rename_folder(folderId, name)`, `delete_folder(folderId)` | Menghapus folder tidak menghapus akunnya |
| `set_folder_collapsed(folderId, collapsed)`, `move_folder(folderId, toIndex)` | |
| `move_account_to_folder(accountId, folderId)` | `null` mengeluarkan dari folder |

**Batas akun berjalan.** Saat akun ditambah atau dibangunkan dan batas sudah penuh, kode inti menidurkan akun berjalan yang paling lama tidak dibuka, lalu memberi tahu lewat `toast`. Akun yang disematkan, `working`, `waiting-approval`, atau sedang ditunggu chat barunya dilewati. Kalau tidak ada yang bisa ditidurkan, fungsinya melempar teks `awake-limit` dan tidak ada yang berubah. UI lalu bertanya: pilih akun yang ditidurkan (`set_account_sleeping`) atau naikkan batas, kemudian ulangi fungsinya.

Akun yang disematkan bisa membuat jumlah akun berjalan melebihi batas setelah batas diturunkan.

Cari dan filter dikerjakan UI dari `accounts`, tanpa fungsi inti.

### Proyek (tahap 3)

| Fungsi | Catatan |
| --- | --- |
| `create_project(name)`, `rename_project(projectId, name)`, `delete_project(projectId)` | |
| `set_project_collapsed(projectId, collapsed)`, `move_project(projectId, toIndex)` | |
| `add_saved_chat(projectId, title, url, accountId)` | Hanya alamat `https://muse.ai` |
| `save_current_chat(projectId, title)` | Menyimpan chat yang sedang terbuka |
| `update_saved_chat(projectId, chatId, title, url, accountId)`, `delete_saved_chat(projectId, chatId)` | |
| `move_saved_chat(fromProjectId, chatId, toProjectId, toIndex)` | |
| `open_saved_chat(projectId, chatId)` | Membangunkan akun terkait lalu membuka chat. Bisa gagal dengan `awake-limit` |
| `start_new_side_chat(projectId, accountId, title)`, `cancel_new_side_chat()` | Hasil akhirnya datang lewat `new-side-chat`. Bisa gagal dengan `awake-limit` |
| `add_chat_tag(projectId, chatId, tag)`, `remove_chat_tag(projectId, chatId, tag)` | Maksimal 12 label, 32 huruf |
| `set_chat_status(projectId, chatId, status)` | `running`, `done`, `stuck`, atau kosong |
| `add_decision_note(projectId, text)`, `update_decision_note(projectId, noteId, text)`, `delete_decision_note(projectId, noteId)` | Maksimal 2.000 huruf |
| `restore_organize(folders, projects, accountFolders)` | Untuk Urungkan; `accountFolders` berisi pasangan `[accountId, folderId]` |

### VPN dan privasi (tahap 4)

| Fungsi | Catatan |
| --- | --- |
| `pick_conf_file()` | Hasil: lokasi berkas atau `null` |
| `import_profile(name, path, profileId)` | `name` kosong: nama berkas dipakai. `profileId` diisi hanya untuk impor ulang. Profil yang masuk langsung terpilih |
| `import_profile_text(name, text, profileId)` | Hapus teks dari layar setelah dikirim |
| `select_profile(profileId)`, `rename_profile(profileId, name)`, `delete_profile(profileId)` | |
| `set_route(pref)` | Hanya `{ kind: "vpn" }` atau `{ kind: "direct" }`. Mematikan VPN memakai IP asli |
| `retry_route()`, `check_ip()` | |
| `open_leak_test()` | Dibuka di halaman akun aktif; akun tidur dibangunkan. Ditolak saat VPN belum tersambung. Pengguna kembali lewat tombol Kembali atau Beranda |
| `set_isolation(settings)` | Kirim objek `Isolation` lengkap. Halaman akun dimuat ulang kalau nilainya berubah, jadi teks yang belum terkirim hilang |
| `set_media_permission(accountId, host, kind, decision)`, `revoke_media_permission(accountId, host, kind)` | `decision`: `once`, `always`, `block`. Setelah diizinkan, pengguna menekan tombol mikrofon sekali lagi |

VPN berlaku untuk semua akun sekaligus. Selama `connecting` atau `failed`, halaman akun disembunyikan, jadi UI harus menampilkan layar penjelas.

**Impor.** Berkas paling besar 64 KB. Berkas yang berisi perintah, berkas yang sudah pernah diimpor, dan berkas dengan lebih dari satu `[Peer]` ditolak dengan alasan yang bisa ditampilkan. Kalau `encryptionAvailable` bernilai `false`, beri tahu sebelum impor bahwa rahasia VPN tersimpan tanpa enkripsi.

**Sambung ulang.** Saat VPN putus, inti mencoba tiga kali. Selama itu `phase` adalah `connecting` dan `message` berisi "Menyambung lagi (percobaan …)". Server yang mati baru ketahuan setelah sekitar satu menit; halaman tidak bocor selama itu, hanya berhenti memuat.

**Zona waktu dan bahasa.** `auto` mengikuti profil yang dipilih, juga saat VPN mati. Tanpa profil, situs melihat nilai asli komputer. `sourceKind: "unknownPlace"` berarti lokasi profil tidak dikenali dan situs melihat UTC; ajak pengguna memilih sendiri atau mengganti nama profil, misalnya "SG - Kerja". Pilihan hanya dari `TIMEZONES` dan `LANGUAGES` di `src/api`.

**Lokasi.** `block` bawaan. `fake` memakai kota dari zona waktu yang dipakai; kalau kotanya tidak diketahui, `effectiveIsolation.geolocation` tetap `block`. `system` membagikan lokasi asli walau VPN menyala, jadi UI wajib memperingatkan.

**WebRTC.** Tidak ada di versi Linux, jadi jangan dibuat saklar. Kirim balik `blockWebrtc` apa adanya.

**Mikrofon dan kamera.** Permintaan pertama selalu ditolak dulu, lalu `media-permission-request` datang. UI bertanya (`once` berlaku 5 menit, `always`, `block`), lalu memberi tahu pengguna untuk menekan tombol mikrofon atau kamera sekali lagi. Pertanyaan yang sama tidak datang lagi dalam 30 detik. `mediaPermissions` menjadi daftar izin yang bisa dicabut.

### Izin otomatis (tahap 5)

| Fungsi | Catatan |
| --- | --- |
| `set_auto_approve(accountId, enabled, acknowledgeWarning)` | Per akun, bawaan mati. Gagal dengan `auto-approve-warning-required` sebelum peringatan disetujui |
| `allow_card(accountId, fingerprint, text)` | Menekan satu kartu yang baru dibaca pengguna dan mengingatnya. `text` = `card.text` persis seperti ditampilkan. Selesai setelah tombolnya benar ditekan (paling lama 8 detik), atau gagal dengan pesan siap tampil. Selalu gagal kalau `canAllow` false |
| `forget_allowed_card(accountId, id)` | Permintaan itu ditanya lagi |
| `clear_auto_approve_log(accountId)` | |

**Aturan inti (0.3.3, diputuskan subri 26 Des 2026: "otomatis ya otomatis").** Selama menyala, semua kartu di akun itu ditekan sendiri, kecuali yang punya `reason`. Kartu dengan `reason` masuk `pendingAutoApprove`:

| `reason` | Isi | `canAllow` |
| --- | --- | --- |
| `sensitive` | hapus, sandi, kode, persetujuan syarat | true |
| `network` | sambung ke jaringan atau komputer lain: Tailscale, VPN, SSH | true |
| `payment` | uang | false, selalu dijawab di halaman Muse |
| `unclear` | tidak terbaca utuh, huruf asing, hanya punya tombol "selalu izinkan", atau sudah ditekan tapi tidak hilang | false |

- **Yang sama tidak ditanya lagi.** Setelah `allow_card`, permintaan yang sama di akun itu ditekan sendiri. `network`: pertanyaan dan situsnya sama, penjelasannya boleh berbeda. `sensitive`: seluruh teks kartu harus sama persis, karena yang dihapus bisa saja hanya disebut di penjelasannya.
- Jawaban yang diberikan di halaman Muse tidak diingat.
- Yang disimpan hanya sidik teks dan pertanyaannya. Di kartu `sensitive`, kata berisi angka disamarkan.
- Tombol "Always allow" atau "Selalu izinkan" milik Muse tidak pernah ditekan.
- Impor cadangan tidak membawa izin otomatis yang menyala maupun kartu yang diingat.

**Kotak keputusan.** Tiap kartu menampilkan `card.text` utuh, alasannya, tombol izinkan kalau `canAllow`, dan tombol buka akun. Menolak dilakukan di halaman Muse.

**Bertanya saat dinyalakan.** Kalau akunnya sedang `waiting-approval`, kartu biasa langsung ditekan tanpa bertanya. Kartu dengan `reason` masuk `pendingAutoApprove` sesaat kemudian (biasanya di bawah 3 detik) dan ditanyakan satu per satu lewat dialog 0.3.2. Kartu yang hilang atau berubah menutup pertanyaannya. Kalau dalam 5 detik tidak ada kartu masuk, tidak ada riwayat baru untuk akun itu, dan akunnya masih `waiting-approval`, beri tahu bahwa kartunya harus dijawab di halaman Muse.

Akun dengan `agentStatus: "waiting-approval"` tanpa isi di `pendingAutoApprove` juga masuk kotak keputusan, tanpa teks kartu. Ini terjadi saat izin otomatis mati.

`summary` ditulis oleh halaman, jadi tampilkan sebagai teks biasa, bukan HTML. Sebuah kartu hilang dari daftar begitu hilang dari halaman. Kotak ini kosong lagi setelah aplikasi ditutup.

### Unduhan, cadangan, kunci, pengaturan (tahap 6)

| Fungsi | Catatan |
| --- | --- |
| `pick_download_dir()` | Hasil: lokasi folder atau `null` kalau dibatalkan |
| `set_download_dir(path)` | `null` kembali ke folder Unduhan bawaan |
| `set_notification_settings(enabled, sound)` | Pemberitahuan komputer: unduhan selesai, VPN putus dan tersambung lagi. `sound` selalu `false`, belum dipakai |
| `set_zoom(zoom)` | 0,5 sampai 1,5. Ukuran halaman Muse semua akun |
| `set_app_settings(closeToTray, autoLockMinutes)` | Menit: 0, 1, 5, 15, 30, 60 |
| `set_lock_password(newPassword, currentPassword)` | Paling sedikit 6 huruf atau angka. `newPassword: null` mematikan kunci. Ditolak saat terkunci |
| `lock_now()`, `unlock_app(password)` | Password salah memberi jeda 1, 2, 4, sampai 60 detik |
| `reset_app_data()` | Menghapus semua akun beserta login, profil VPN, proyek, dan pengaturan. Bisa dipakai saat terkunci (lupa password). UI wajib konfirmasi |
| `export_backup(password)` | Paling sedikit 8 huruf atau angka. Kode inti membuka jendela simpan. Hasil: `{ path, skippedSecrets }` atau `null` kalau dibatalkan |
| `pick_backup_file()` | Hasil: lokasi berkas atau `null` kalau dibatalkan |
| `read_backup(path, password)` | Tidak mengubah apa pun. Hasil: `{ accounts, profiles, projects, removedAccounts }` |
| `import_backup(path, password)` | Mengganti isi aplikasi. Kalau gagal diperiksa, tidak ada yang berubah |

**Layar kunci.** Saat `locked` bernilai `true`, UI hanya menampilkan layar kunci: tidak ada nama akun, daftar, dialog, atau pemberitahuan lama di belakangnya, juga untuk tombol keyboard dan pembaca layar. Semua dialog yang terbuka ditutup. Aplikasi yang dibuka dengan kunci terpasang langsung mulai dalam keadaan terkunci, jadi snapshot pertama sudah `locked: true`.

- Unduhan yang terputus (terkunci, VPN putus, server berhenti) tidak pernah dilaporkan selesai: file yang belum lengkap dihapus dan `toast` memberi tahu. Kalau terjadi saat terkunci, `toast` dikirim setelah kunci dibuka.
- Selama terkunci, sambungan semua akun ditahan dan izin otomatis tidak jalan. Setelah dibuka, halaman akun dimuat ulang, jadi tulisan yang belum dikirim hilang.
- Kunci otomatis menghitung sentuhan keyboard dan mouse di jendela aplikasi, termasuk di halaman Muse. Kode inti mencatatnya sendiri, UI tidak perlu mengirim apa pun.
- Kunci menahan orang yang membuka aplikasi ini. Data di folder pengguna tidak ikut terkunci. UI mengatakannya apa adanya.
- Password kunci tidak bisa dipulihkan. Jalan keluar satu-satunya `reset_app_data()`.
- Peringatkan, tanpa melarang, kalau password kurang dari 10 huruf atau hanya angka.

**Cadangan.** Berkasnya dikunci dengan password pilihan pengguna. Password itu tidak disimpan dan tidak bisa dipulihkan.

- Ikut: nama akun, email, folder, proyek, catatan, profil VPN beserta rahasianya, dan pengaturan.
- Tidak ikut: login Muse, password kunci, folder unduhan, izin otomatis yang menyala, kartu yang diingat, dan izin mikrofon atau kamera yang bernilai izinkan.
- Urutan memulihkan: `pick_backup_file()`, minta password, `read_backup()`, tampilkan isinya, lalu `import_backup()` setelah pengguna setuju. Akun yang sama tetap login. Akun di `removedAccounts` dihapus beserta loginnya, jadi sebutkan namanya.

## 6. Jangan dipakai

Fungsi rute lain, Room, broadcast, dan cookie sudah dihapus di tahap 2. Yang masih ada tetapi tidak untuk UI:
`set_theme` dan `set_ui_language` (tema mengikuti komputer, bahasa hanya Indonesia), `set_manual_password`, `ping_profile` (server WireGuard tidak menjawab uji itu, jadi hasilnya menyesatkan), `check_update`, `install_update`, `skip_update_version`.

## 7. Permintaan perubahan

TERWOK mengirim permintaan ke KEPALA RUMAH: data atau fungsi yang kurang, layar yang membutuhkannya, dan tahapnya. Kontrak diperbarui sebelum kodenya dibuat.
