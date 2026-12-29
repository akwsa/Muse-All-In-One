# Muse-All-In-One

Aplikasi desktop Linux untuk membuka banyak akun muse.ai dalam satu jendela ringan. Login tiap akun terpisah.
Fork dari [Muse Deck](https://github.com/moccalatte/muse-deck) v0.5.0 (Tauri 2, lisensi MIT), commit acuan `443e983`.

**Status:** rencana disetujui. Tahap 1 dan tahap 2 (versi 0.1.1, tampilan playful) diterima subri 26 Des 2026. Tahap 3 (versi 0.1.2, perbaikan 0.1.3) diterima subri 26 Des 2026. Tahap 4 (versi 0.2.0) diterima subri 26 Des 2026. Tahap 5 (versi 0.3.0, perbaikan 0.3.1, 0.3.2, dan 0.3.3) diterima subri 28 Des 2026. Tahap 6 (versi 0.4.0) diterima subri 28 Des 2026. Tahap 7 (versi 0.5.0: backup profil dan Android) diterima subri 29 Des 2026.

## Baca dulu

Folder `Docs/` hanya ada di komputer subri dan tidak ikut ke GitHub (diminta subri 29 Des 2026). Jangan di-`git add -f`.

1. `Docs/PRD.md`: kebutuhan produk. Bagian "(tebakan)" belum final. Keputusan di bawah lebih baru daripada PRD.
2. `Docs/RENCANA.md`: tahap, pembagian tugas, urutan.
3. `Docs/KONTRAK.md`: fungsi dan data antara kode inti dan UI.
4. `Docs/ui/DESAIN.md`: rancangan tampilan.

## Keputusan subri (26 Des 2026)

- Titik awal: fork Muse Deck.
- Dasar: tambah, ganti nama, hapus akun; login terpisah dan tersimpan; pindah akun dari satu jendela.
- Fitur versi pertama: tidurkan akun; cari, filter, sematkan; token mingguan; status agen dan kotak keputusan; izin otomatis; VPN WireGuard; isolasi privasi; folder dan proyek; unduhan rapi, cadangan, kunci aplikasi.
- Tidak masuk: rute lain (proxy, VLESS/VMess, SSH) serta Room dan broadcast.
- Login Muse: email + kode OTP.
- Akun terdaftar tidak dibatasi. Akun berjalan bersamaan: 5 secara bawaan, bisa ditambah.
- Tampilan mengikuti `Docs/ui/OPENBOT.png`: rel ikon + daftar akun.
- Linux dulu. Komputer uji: Ubuntu 24.04, Wayland.
- **Android dan backup profil (29 Des 2026, versi 0.5.0):** aplikasi Android baru yang ringan, bukan milik Muse Deck. Isinya: kelola dan pindah akun, unduhan, izin otomatis, token dan status, buka backup dari laptop. Hanya akun yang dibuka yang berjalan. Tanpa VPN dan kunci aplikasi. Backup profil menyertakan login Muse, dikunci password, dan hanya menambah akun.

Fitur di luar daftar ini harus ditanyakan ke subri dulu.

## Nomor versi (MAJOR.MINOR.PATCH)

Naikkan sendiri pada setiap paket yang dikirim ke subri, tanpa bertanya:

- **MINOR** naik untuk penambahan fitur, termasuk setiap tahap baru. PATCH kembali ke 0.
- **PATCH** naik untuk perbaikan bug di atas rilis itu.
- **MAJOR** tetap 0 sampai subri memutuskan.
- Tahap 2 = 0.1.1 dan tahap 3 = 0.1.2, perbaikannya 0.1.3 (ditetapkan subri). Berikutnya: tahap 4 = 0.2.0, tahap 5 = 0.3.0, tahap 6 = 0.4.0.
- Ubah di `package.json`, `package-lock.json` (dua tempat), `src-tauri/Cargo.toml`, `src-tauri/Cargo.lock`, `src-tauri/tauri.conf.json`, dan `android/app/build.gradle.kts` (`versionName`, dan `versionCode` yang harus selalu naik: 0.5.0 = 500).

## Pembagian kerja

| Pemilik | Folder dan berkas |
| --- | --- |
| KEPALA RUMAH (memimpin, kode inti) | `src-tauri/`, `android/` selain bagian TERWOK, `src/api/`, `tests/`, `scripts/`, `.github/`, konfigurasi build, `LICENSE`, `CLAUDE.md`, `Docs/KONTRAK.md`, `Docs/RENCANA.md` |
| TERWOK (seluruh UI) | `index.html`, `src/` selain `src/api/`, `Docs/ui/`, `ui/` dan `res/` di Android (rinciannya di `Docs/KONTRAK.md` bagian 8) |
| subri | `Docs/PRD.md`, semua keputusan produk |

- Jangan mengubah berkas milik pihak lain. Minta perubahan kepada pemiliknya.
- UI memanggil kode inti hanya lewat `src/api/`, tidak langsung dengan `invoke`.
- Kontrak berubah dulu, baru kode. Pemilik kontrak memberi tahu TERWOK.

## Aturan keamanan

- Jangan meminta, membaca, mencatat, atau menyimpan password maupun kode OTP Muse. Hanya email yang boleh disimpan, atas pilihan pengguna.
- Tiap akun memakai folder data sendiri. Jendela login tambahan memakai folder akun yang sama.
- Halaman muse.ai tidak boleh mendapat akses ke perintah Tauri. Hanya webview `shell` yang boleh.
- VPN gagal tertutup: selama VPN diminta tetapi belum terbukti tersambung, halaman akun diblokir. Jangan diam-diam kembali ke IP asli.
- Kunci VPN tidak boleh sampai ke UI (kecuali teks yang baru ditempel pengguna), log, atau git.
- Izin otomatis mati secara bawaan dan per akun. Selama menyala, semua kartu ditekan sendiri kecuali uang, hal sensitif (sandi, kode, hapus, syarat), sambungan jaringan, dan kartu yang tidak terbaca (diputuskan subri 26 Des 2026). Kartu sensitif dan jaringan yang pernah diizinkan dari aplikasi tidak ditanya lagi kalau permintaannya sama. Kartu pembayaran tidak pernah ditekan otomatis.
- Fitur yang membaca halaman muse.ai boleh gagal, tetapi tidak boleh mengarang angka atau status.

## Aturan fork

- Simpan `LICENSE` MIT asli beserta hak cipta "Muse Deck contributors", juga di installer.
- Identitas aplikasi, folder data, nama kunci di keyring, dan format cadangan harus berbeda dari Muse Deck, supaya keduanya bisa terpasang bersamaan.
- Cek pembaruan dimatikan lewat `UPDATES_ENABLED` di `src-tauri/src/update.rs`, karena alamatnya masih rilis Muse Deck. Jangan dinyalakan sebelum ada rilis sendiri.
- Dokumen asli Muse Deck dipindah ke `Docs/muse-deck/`. Jangan membuat folder `docs/` kedua.
- Jangan menyalin kode, ikon, logo, atau maskot OpenBot (PolyForm Noncommercial) dan OpenMausBot. Ambil gayanya saja.

## Irama pengecekan (diminta subri 28 Des 2026)

Beberapa perubahan, satu kali pengecekan:

- Kumpulkan perbaikan dan fitur kecil menjadi satu paket. Jangan mengirim paket untuk tiap perubahan.
- Selama mengerjakan: cukup uji otomatis untuk bagian yang berubah. Uji di aplikasi terpaket satu kali, di akhir kumpulan, untuk bagian yang berubah dan jalur utama (buka, pindah akun, tutup, buka lagi).
- Jangan mengulang uji bagian yang tidak tersentuh.
- subri mencoba satu kali per paket, paling banyak 3 hal. Pemakaian sehari-hari dihitung sebagai uji.
- Tidak boleh dilewati kalau kodenya tersentuh: pemisahan login, VPN, hapus data, kunci, dan cadangan.
- Paket boleh dikirim sendiri di luar kumpulan hanya untuk data hilang, login rusak, atau kebocoran.

## Sebelum menyebut pekerjaan selesai

```bash
npm run typecheck && npm run build
for f in tests/*.test.mjs; do node "$f"; done
cargo fmt --manifest-path src-tauri/Cargo.toml --all --check
cargo clippy --manifest-path src-tauri/Cargo.toml --workspace --all-targets -- -D warnings
cargo test --manifest-path src-tauri/Cargo.toml --workspace
# Android
cargo fmt --manifest-path android/native/Cargo.toml --check
cargo clippy --manifest-path android/native/Cargo.toml --all-targets -- -D warnings
cargo test --manifest-path android/native/Cargo.toml
bash scripts/android-release.sh
```

- APK rilis butuh kunci di `~/.config/muse-all-in-one-keys` (di luar repo). Jangan membuat kunci baru kalau yang lama ada: HP menolak pembaruan dengan kunci lain.

- Uji juga tutup lalu buka ulang aplikasi untuk semua hal yang disimpan.
- Login asli hanya bisa dibuktikan oleh subri. Laporkan apa yang terbukti dan apa yang belum.
- Proyek berada di HDD berformat Windows. Taruh hasil build Rust di disk sistem lewat `CARGO_TARGET_DIR`.
- Commit atau push hanya kalau subri meminta.
