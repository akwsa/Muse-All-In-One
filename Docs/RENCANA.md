# Rencana bertahap (disetujui subri, 26 Des 2026)

26 Des 2026 · KEPALA RUMAH

KR = KEPALA RUMAH (kode inti). TW = TERWOK (UI). Kepemilikan folder ada di `CLAUDE.md`.
Sejak 28 Des 2026, atas permintaan subri: beberapa perubahan dikumpulkan menjadi satu paket dan dicek satu kali. Aturannya di `CLAUDE.md`, bagian "Irama pengecekan". Sebelumnya tiap tahap diuji dan diterima sendiri-sendiri.

```mermaid
flowchart LR
  T1[1. Dua akun terpisah] --> T2[2. UI baru dan akun]
  T2 --> T3[3. Tidur, cari, folder, proyek]
  T3 --> T4[4. VPN dan privasi]
  T4 --> T5[5. Token, status, izin otomatis]
  T5 --> T6[6. Unduhan, cadangan, kunci, installer]
```

## Tahap 1: dua akun login terpisah

Tampilan lama Muse Deck dipakai sementara sebagai alat uji. Tidak ada UI yang diubah.

**KR** (`src-tauri/`, konfigurasi, `LICENSE`)
- Ambil kode Muse Deck ke folder proyek tanpa menimpa `Docs/`.
- Ganti identitas aplikasi, folder data, nama keyring, dan format cadangan.
- Matikan cek pembaruan ke rilis Muse Deck.
- Bangun di Ubuntu 24.04, lalu uji pemisahan dengan dua halaman lokal: cookie dan penyimpanan tidak boleh saling terlihat.

**Hasil 26 Des 2026** (halaman uji lokal, layar uji X11): kode, identitas, dan `.deb` selesai.
Tiga akun punya cookie dan penyimpanan sendiri, 42 perpindahan benar tanpa muat ulang, data dua akun utuh setelah akun ketiga dihapus dan aplikasi dibuka lagi.
Login asli oleh subri: akun 1 dan akun 2 berhasil lewat email + OTP, perpindahan normal.
Ditemukan: di GNOME Wayland isi jendela terpotong setinggi bilah judul, jadi tombol **Hapus** di menu akun tidak terlihat. Diperbaiki di `lib.rs` (`track_webview_room`). Uji di GNOME Wayland: dialog hapus muncul 40/40, akun ketiga terhapus, dua akun lain tetap ada.
Sisa kecil: folder profil kosong akun yang dihapus bisa muncul lagi, tanpa berkas di dalamnya.
Diterima subri 26 Des 2026, dengan satu temuan: halaman akun putih setelah VPN tersambung.
Penyebab: saat aplikasi dibuka, halaman dimuat ketika jalur masih diblokir, gagal, lalu hanya dimuat ulang dalam keadaan kosong. Sekarang alamatnya dibuka lagi (`isolation.rs`, `reload_script`). Diuji di GNOME Wayland dengan jalur yang awalnya diblokir; belum diuji dengan profil VPN asli subri.

**TW** (`Docs/ui/`)
- Perbarui `DESAIN.md` sesuai fitur terpilih dan `KONTRAK.md`. Belum menulis kode UI.

**Selesai jika** (login dilakukan subri):
- [x] Dua akun masuk dengan email + OTP.
- [x] Pindah bolak-balik tidak menukar akun dan tidak memuat ulang halaman.
- [x] Keduanya tetap login setelah aplikasi ditutup dan dibuka lagi.
- [x] Menghapus akun uji ketiga tidak mengganggu dua akun lain.

**Kalau OTP ditolak:** berhenti, laporkan penyebabnya, dan jangan lanjut ke tahap 2.

## Tahap 2: UI baru dan akun dasar

**Urutan:** tahap 1 lulus → KR menyerahkan `src/api/` → TW mulai kode UI → KR menghapus kode lama.

**KR** (`src-tauri/`, `src/api/`)
- Buat `src/api/`: tipe data, pemanggil fungsi, dan data contoh, supaya TW bisa bekerja tanpa akun asli.
- Tambah status halaman (memuat, siap, gagal, berhenti), warna akun, dan ukuran header baru.
- Setelah UI baru jalan: hapus kode rute lain, Room, dan impor cookie.

**TW** (`index.html`, `src/` selain `src/api/`)
- Rel ikon, daftar akun, header, area halaman, dialog tambah/ganti nama/hapus, layar kosong, memuat, dan error.
- Hapus tampilan lama Muse Deck, termasuk `main.ts`, `roomchat.ts`, dan `styles.css`.

**Status 26 Des 2026 (versi 0.1.1):** UI baru dari TW jalan di aplikasi asli. Kode VLESS/VMess, SSH, Room, broadcast, dan impor cookie sudah dihapus. Pesan kode inti yang bisa muncul di tahap ini sudah berbahasa Indonesia; pesan fitur tahap berikutnya masih Inggris.

Diuji di GNOME Wayland tersembunyi dengan data terpisah: tambah, ganti nama, hapus, pindah, muat ulang, buka ulang aplikasi, halaman berhenti lalu dibuka lagi, VPN menyambung/gagal/coba lagi/dimatikan (profil palsu), dan menu lewat keyboard.
Belum diuji: login asli dan profil VPN asli subri di versi ini, serta jendela login tambahan.

Catatan:
- Rute proxy manual tetap ada di kode inti sebagai alat uji jalur yang diblokir. UI tidak menampilkannya.
- `android/` dan tesnya dibiarkan untuk platform lain nanti.
- Tes Node yang membaca tampilan lama, Room, dan rute lain dihapus. Tes folder/proyek versi lama ada di git (`443e983:tests/organize.test.mjs`) sebagai bahan tahap 3.

**Selesai jika:** semua uji tahap 1 lulus lagi di UI baru, dan tampilannya disetujui subri.

**Diterima subri 26 Des 2026** ("udah pas"), setelah tampilan dibuat lebih playful.

## Tahap 3: tidur, cari, folder, proyek

| KR | TW |
| --- | --- |
| Batas akun berjalan, tidurkan otomatis, lihat akun tidur tanpa membangunkannya | Layar akun tidur, pengaturan batas |
| Pastikan folder dan proyek tersimpan | Cari, filter, sematan, folder, halaman Proyek |

**Urutan:** cari, filter, sematan, folder, dan proyek bisa langsung dikerjakan TW. Fungsi `view_account` sudah siap.
**Selesai jika:** akun keenam mengikuti aturan batas, dan akun yang dibangunkan tetap login.

**Status 26 Des 2026 (versi 0.1.2):** kode inti dan UI selesai, menunggu diterima subri. Diuji di aplikasi asli dengan halaman uji lokal: batas akun dan dialognya, layar tidur, akun yang dibangunkan membawa data login yang sama, sematan, folder, cari dan filter, proyek (tautan, chat baru, label, catatan), Urungkan, tema gelap, jendela 900x600, dan rute yang diblokir (tidak ada permintaan lolos). Akun tidur masih menyisakan sekitar 10 MB RAM sampai aplikasi ditutup. Belum diuji: login Muse asli, VPN asli, akun yang sedang bekerja atau menunggu izin (baru tes kode), pembaca layar.

**Perbaikan 26 Des 2026 (versi 0.1.3):** subri menguji 0.1.2: tidur, folder, cari, dan proyek aman. Diperbaiki: konfirmasi jelas di sebelah Simpan tiap kali batas akun disimpan, "N dari M akun berjalan" di Pengaturan, dan pesan "Chat … tersimpan" hilang saat chatnya dihapus. Dialog batas penuh lewat Bangunkan sudah diuji di aplikasi asli dan berfungsi; ia hanya muncul kalau batas penuh dan semua akun yang berjalan tidak boleh ditidurkan. Diterima subri 26 Des 2026.

## Tahap 4: VPN dan isolasi privasi

**Versi:** 0.2.0

| KR | TW |
| --- | --- |
| Uji VPN, blokir saat putus, uji kebocoran IP | Halaman VPN: impor profil, saklar, status, IP |
| Atur bawaan isolasi privasi | Pengaturan zona waktu, bahasa, lokasi, mikrofon, kamera |

**Urutan:** KR membuktikan blokir saat putus dulu, baru TW menyambungkan saklar.
**Dari subri:** satu berkas `.conf` WireGuard, diimpor sendiri lewat aplikasi.
**Selesai jika:** IP berubah saat VPN aktif, dan halaman terblokir saat VPN diputus paksa.

**Hasil inti 26 Des 2026** (server VPN uji di jaringan terpisah, bukan VPN asli subri):
- IP berubah lewat VPN. Mesin VPN dimatikan paksa dan server diputus empat menit: tidak ada satu pun permintaan halaman lewat koneksi asli. Hanya pemeriksa IP milik aplikasi yang memakainya.
- Diperbaiki: nama situs bocor ke DNS penyedia internet (dari `dns-prefetch` dan dari `.conf` tanpa baris DNS), sambung ulang berhenti setelah satu kali (sekarang tiga), dan header bahasa tidak sama dengan bahasa halaman.
- Tanpa profil, situs melihat zona waktu dan bahasa asli. Jendela login ikut lewat VPN.

**Status 26 Des 2026 (versi 0.2.0):** diterima subri. Diuji di aplikasi asli dengan server VPN uji: impor berkas dan teks, ganti nama, hapus, pindah profil, VPN gagal saat aplikasi dibuka, server putus lalu "Coba lagi", rahasia profil rusak, peringatan tanpa enkripsi, pilihan privasi, izin mikrofon, mode gelap, jendela 900x600.
- Diperbaiki: layar tertahan di "Menyambung" setelah profil terakhir dihapus, mesin VPN tetap jalan setelah profilnya dihapus, Escape tidak menutup dialog mikrofon.
- Belum diuji: penyedia VPN asli, akun Muse yang sudah login, dua permintaan izin sekaligus, pembaca layar, mode gerak dikurangi.

## Tahap 5: token, status agen, izin otomatis

**Versi:** 0.3.0

| KR | TW |
| --- | --- |
| Cocokkan pembaca halaman dengan muse.ai saat ini | Token di baris akun, penanda status |
| Uji aturan izin otomatis, termasuk larangan kartu pembayaran | Kotak keputusan, peringatan awal, daftar kepercayaan, riwayat |

**Urutan:** TW bisa mulai dengan data contoh. Izin otomatis baru dinyalakan setelah uji KR lulus.
**Dari subri:** baca [aturan Muse](https://muse.ai/terms) soal banyak akun, otomatisasi, dan VPN sebelum tahap 4 dan 5.
**Selesai jika:** angka cocok dengan halaman Usage Muse, dan kartu yang tidak dipercaya tidak ditekan.

**Hasil (0.3.0, diserahkan 26 Des 2026, diterima subri 28 Des 2026):**

- Diuji di aplikasi asli dengan halaman uji lokal, bukan muse.ai. Kartu yang tidak dipercaya, kartu uang, dan kartu yang tidak terbaca utuh tidak ditekan, juga saat seluruh chat-nya dipercaya. Akun dengan izin otomatis mati tidak menekan apa pun.
- Mode "pintar" bawaan Muse Deck dihapus karena menekan kartu dari situs yang tidak dipercaya.
- Belum diuji: tulisan dan susunan asli halaman Usage dan kartu izin Muse. Perlu tangkapan layar dari subri.
- Subri mencoba 0.3.0 di muse.ai: berfungsi normal, kecuali jendela sambung Gmail putih kosong.
- **0.3.1:** jendela yang dibuka halaman Muse boleh mengikuti alamat https mana pun (tetap profil akun dan proxy yang sama, tidak bisa ke alamat jaringan rumah), halaman balik ke muse.ai dimuat dan tidak lagi dipotong, jendela tertutup saat halamannya menutup diri, dan judulnya menampilkan alamat situs serta nama akun. Halaman akun tetap memakai daftar situs yang pendek. Termasuk keterangan kartu yang diperjelas TERWOK. Diuji dengan halaman tiruan; sambungan Gmail asli belum diuji.
- **0.3.2:** saat izin otomatis dinyalakan di akun yang sedang menunggu izin, muncul pertanyaan "Izinkan kartu ini juga?" dengan isi kartu selengkapnya (disetujui subri 26 Des 2026). "Izinkan sekali" hanya menekan kartu itu dan tidak menambah daftar percaya; tombolnya juga ada di tiap kartu Kotak keputusan. Kartu uang, sensitif, dan tidak jelas tetap diputuskan di halaman Muse. Tampilan oleh TERWOK. Diuji di aplikasi terpaket dengan halaman tiruan; kartu Muse asli belum diuji. Juga memperbaiki halaman Kotak keputusan yang meloncat ke tombol berfokus saat digambar ulang. Sisa yang diketahui: kartu yang muncul atau hilang di atas posisi baca masih menggeser isi di bawahnya; tahan posisinya di perbaikan berikutnya.
- **0.3.3:** izin otomatis benar-benar otomatis (keputusan subri 26 Des 2026): semua kartu biasa langsung ditekan, tanpa daftar percaya. Sandi, kode, hapus, syarat, dan sambungan jaringan ditanyakan sekali; permintaan yang sama tidak ditanya lagi, dan bisa dihapus dari "Tidak ditanya lagi". Uang dan kartu yang tidak terbaca selalu ditanyakan. Akun baru diberi nama "Account (angka)". Sinyal halaman kini antre dan dikonfirmasi satu per satu (`outbox.rs`), karena di akun yang tidak sedang tampil kartu bisa saling menimpa. Tampilan oleh TERWOK. Diuji di aplikasi terpaket dengan halaman tiruan; kartu Muse asli belum diuji.

## Tahap 6: unduhan, cadangan, kunci, installer

**Versi:** 0.4.0

| KR | TW |
| --- | --- |
| Uji unduhan, cadangan terenkripsi, kunci aplikasi; naikkan batas 100 akun saat memulihkan cadangan | Pengaturan, layar kunci, dialog cadangan |
| Buat installer `.deb`, catat pemakaian RAM dengan 1 dan 5 akun | Ikon aplikasi, pemeriksaan akhir tampilan |

**Selesai jika:** `.deb` terpasang di komputer subri dan satu kali pengecekan singkat lulus: akun lama masih login, VPN tersambung, kunci dan unduhan berfungsi. (Diringkas 28 Des 2026 atas permintaan subri; semula mengulang seluruh uji tahap 1 sampai 5.)

**Hasil 0.4.0 (terpasang dan diterima subri 28 Des 2026):**

- **RAM di aplikasi terpaket dengan halaman tiruan sederhana:** 230 MB dengan 1 akun berjalan, 501 MB dengan 5 akun berjalan. Halaman Muse asli jauh lebih berat: aplikasi 0.3.3 subri memakai sekitar 854 MB.
- **Diuji di aplikasi terpaket:** unduhan, folder unduhan, cadangan dan pemulihan, kunci (manual, otomatis, saat mulai, password salah), hapus semua data, tidur dan bangun, batas 5 akun, hapus akun, proyek, izin otomatis, serta VPN yang gagal tersambung (halaman akun tidak pernah lewat jalur asli).
- **Diperbaiki selama pengujian:** folder akun yang dihapus muncul lagi; halaman akun menutupi layar lain setelah jendela disembunyikan; unduhan yang terputus dilaporkan selesai padahal filenya terpotong; klik ganda bisa langsung menghapus semua data (kini wajib mengetik HAPUS, oleh TERWOK).
- **Belum diuji di 0.4.0:** halaman dan login Muse asli, VPN yang tersambung, dan uji kebocoran VPN lengkap (jaringan uji ditolak pengaman Ubuntu; terakhir lulus di 0.2.0). Tampilan pemberitahuan di desktop: hanya pengirimannya yang diuji.

## Usulan yang ikut disetujui bersama rencana ini

1. **Akun keenam:** akun yang paling lama tidak dibuka ditidurkan otomatis. Akun yang disematkan, sedang bekerja, atau menunggu izin dilewati. Kalau tidak ada yang bisa ditidurkan, aplikasi bertanya.
2. **Klik akun tidur:** menampilkan layar "Bangunkan", sesuai rancangan TERWOK.
3. **Isolasi privasi:** tanpa profil VPN, situs melihat zona waktu dan bahasa asli komputer. Bawaan Muse Deck adalah UTC dan bahasa Inggris. Begitu profil VPN dipilih, nilainya mengikuti lokasi profil.
4. **Pembaruan aplikasi:** cek otomatis dimatikan di versi pertama.
5. **Pemakai:** dianggap untuk subri sendiri dulu.
