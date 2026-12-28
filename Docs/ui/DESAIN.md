# Desain tampilan (draf untuk disetujui)

26 Des 2026 · TERWOK (UI) · disesuaikan dengan keputusan di `CLAUDE.md` dan `KONTRAK.md` 0.1

Gaya aplikasi chat: akun di kiri, halaman muse.ai di kanan. Mengikuti OpenBot: rel ikon di samping daftar akun.

Bahan yang dipakai: `PRD.md`, `OPENMUSEBOT.png`, `OPENBOT.png`, catatan desain OpenMausBot, dan kode serta screenshot Muse Deck. Kode tidak disalin.

## 1. Yang diambil dari tiap referensi

### OpenBot (acuan utama, pilihan subri)

| Diambil | Alasan |
| --- | --- |
| Rel ikon sempit di paling kiri | Menu aplikasi terpisah dari daftar akun |
| Panel daftar dengan cari dan tombol tambah di atas | Letaknya sudah lazim |
| Baris daftar: avatar, nama, baris kedua | Akun terbaca sekilas |
| Baris terpilih berupa kotak membulat | Akun yang terbuka jelas terlihat |
| Penanda kecil di sudut avatar | Status terbaca tanpa kolom tambahan |
| Nama yang terbuka berbentuk pil di header | Selalu tahu sedang di akun mana |
| Abu gelap bertingkat, avatar berwarna | Tiga area terbedakan tanpa banyak garis |

### OpenMausBot (pelengkap)

| Diambil | Alasan |
| --- | --- |
| Tenang saat diam, warna hanya untuk penanda | Mata langsung ke halaman Muse |
| Setiap keadaan (kosong, memuat, error) dirancang | Aplikasi tidak pernah tampak macet |

### Yang tidak diambil

- Tab, angka belum dibaca, waktu, cuplikan pesan, dan rel avatar di kanan. Tidak termasuk fitur versi pertama.
- Logo, ikon, maskot, avatar, dan kode. OpenBot berlisensi PolyForm Noncommercial, jadi hanya gayanya yang ditiru.

### Pembeda dari Muse Deck

Muse Deck juga memakai rel ikon dan kolom akun, jadi kerangkanya mirip. Bedanya harus datang dari hal berikut:

| Muse Deck | Aplikasi ini |
| --- | --- |
| Rel dan kolom akun yang padat | Rel lima ikon, satu panel yang isinya mengikuti ikon |
| Bilah atas dengan alamat web dan zoom | Header berisi pil nama akun dan muat ulang |
| Bilah status di bawah | Tidak ada |
| Saklar di setiap baris akun | Status berupa penanda, aksi ada di menu |
| Tombol besar bertumpuk di bawah daftar | Satu tombol tambah di atas |
| Biru terang, awalnya terang | Abu netral, mengikuti tema sistem, warna milik akun |

## 2. Susunan layar utama

```text
┌────┬──────────────────────┬──────────────────────────────────────────┐
│ ◉  │ [Cari akun  ][≡][+]  │ ((K) Kerja)                         [⟳]  │
│ ▤  │                      ├▀▀▀▀▀▀▀▀ garis 3px warna akun ▀▀▀▀▀▀▀▀▀▀▀┤
│ ✓² │ Disematkan           │                                          │
│ ⛨  │ ▌(K) Kerja       [⋯] │                                          │
│    │ ▌    Bekerja · 62%   │          Halaman muse.ai                 │
│    │ ▾ Usaha              │          (tampilan milik Meta)           │
│    │  (T) Toko            │                                          │
│    │      Tidur           │                                          │
│ ⚙  │ 3 dari 5 berjalan    │                                          │
└────┴──────────────────────┴──────────────────────────────────────────┘
 52px        264px                        sisa lebar
```

### Rel ikon

| Ikon | Panel daftar | Area kanan |
| --- | --- | --- |
| Akun | Daftar akun | Halaman Muse |
| Proyek | Daftar proyek dan chat tersimpan | Halaman Muse tetap tampil |
| Keputusan (dengan angka) | Daftar yang menunggu izin | Halaman Muse tetap tampil |
| VPN (titik status) | Daftar profil VPN | Halaman VPN dan privasi |
| Pengaturan (di bawah) | Daftar bagian | Halaman pengaturan |

- VPN dan Pengaturan menyembunyikan halaman Muse (`set_modal_open`). Jendela login yang sedang terbuka ikut tertutup, jadi aplikasi bertanya dulu.

### Daftar akun

- Lebar 264px. Tinggi baris 60px, avatar 40px.
- Avatar: lingkaran berwarna dengan inisial. Sepuluh warna, berulang mulai akun ke-11.
- Jumlah akun tidak dibatasi. Daftar bisa digulir.
- Baris kedua: status, lalu sisa token mingguan ("sisa 62%") dan tambahan jika ada. Kalau belum diketahui, angkanya disembunyikan.
- Urutan: **Disematkan**, lalu folder (bisa dilipat), lalu akun tanpa folder.
- Cari menyaring nama. Tombol filter: Semua, Berjalan, Tidur, Menunggu izin.
- Di bawah daftar: "3 dari 5 berjalan" dan **Tidurkan lainnya**, dengan hasil RAM yang dibebaskan.
- Menu `⋯` atau klik kanan: **Sematkan**, **Tidurkan / Bangunkan**, **Pindah ke folder**, **Izin otomatis**, **Ganti nama**, **Muat ulang**, **Hapus**.
- Jendela minimum 900×600. Di bawah 1000px panel daftar menyempit jadi 72px pada tampilan Akun. Rel tetap.

### Proyek

- Proyek bisa dilipat. Isinya chat tersimpan: judul, akun, label, dan status (berjalan, selesai, macet).
- Klik chat membangunkan akunnya lalu membukanya.
- Tombol: **Proyek baru**, **Simpan chat ini**, **Chat baru di proyek**.
- Catatan keputusan per proyek dibuka di dalam panel.

### Keputusan

- Kartu per permintaan: akun, situs, kategori, ringkasan, dan tombol **Buka akun**.
- **Percayai** untuk situs, kategori, atau chat. Tombol ini tidak ada pada kartu pembayaran.
- Akun yang menunggu izin tanpa rincian kartu tetap muncul dengan **Buka akun**.
- Riwayat izin otomatis ada di bawah, bisa dikosongkan.
- Mengaktifkan izin otomatis (mati secara bawaan, per akun) selalu didahului dialog peringatan.

### VPN dan privasi

- Daftar profil: tambah dari berkas `.conf` atau tempel teks, ganti nama, hapus, cek ping.
- Area kanan: saklar VPN untuk semua akun, status, IP asli dan IP VPN, **Cek IP**, **Uji kebocoran**.
- Di bawahnya: zona waktu, bahasa, lokasi, WebRTC, serta daftar izin mikrofon dan kamera.
- Tanpa profil VPN, halaman menyebut bahwa situs melihat zona waktu dan bahasa asli komputer. Setelah profil dipilih, nilainya mengikuti lokasi profil.

### Halaman Muse

- Mengisi seluruh area di bawah header (tinggi 48px).
- Garis warna akun membedakan akun, karena halaman muse.ai terlihat sama di semua akun.
- Isi halaman tidak diubah, disisipi gaya, atau ditimpa.

**Batasan teknis:** halaman akun adalah lapisan tersendiri yang selalu berada di atas tampilan aplikasi (terlihat di kode Muse Deck yang memakai Tauri). Akibatnya:

- Menu `⋯` harus muat di dalam lebar rel dan panel daftar. Kalau daftar menyempit, menu melebarkan panel sementara.
- Dialog tampil di area kanan, dan halaman Muse disembunyikan sementara.
- Pemberitahuan singkat muncul di dalam panel daftar, bukan melayang di atas halaman.

### Status akun

Baris kedua menampilkan satu status. Kalau ada beberapa, yang paling atas di tabel ini yang dipakai.

| Status | Penanda di avatar | Teks | Sumber data |
| --- | --- | --- | --- |
| Tidur | bulan, avatar 50% | Tidur | `sleeping` |
| Menunggu VPN | tidak ada | Menunggu VPN (VPN menyambung atau gagal) | `route`, `phase` |
| Gagal | segitiga merah | Gagal dimuat / Halaman berhenti | `pageState` |
| Memuat | cincin berputar | Memuat… | `pageState` |
| Perlu login | titik kuning berongga | Mungkin perlu login | `sessionStatus` |
| Menunggu izin | tanda seru kuning | Menunggu izin | `agentStatus` |
| Mungkin macet | tanda tanya | Mungkin macet | `agentStatus` |
| Bekerja | tiga titik | Bekerja | `agentStatus` |
| Selesai | centang | Selesai | `agentStatus` |
| Diam atau tidak diketahui | tidak ada | Aktif | |

- Bentuk penanda dan teks selalu berbeda, jadi status tidak bergantung pada warna.
- Status dari halaman Muse hanya perkiraan, jadi teksnya tidak dibuat seolah pasti.

## 3. Warna, huruf, jarak, ikon

### Warna antarmuka

Mode gelap dan terang mengikuti tema sistem.

| Peran | Gelap | Terang |
| --- | --- | --- |
| Latar rel ikon | `#0E0F10` | `#E9EBED` |
| Latar panel daftar | `#121416` | `#F1F2F3` |
| Latar utama | `#181B1E` | `#FFFFFF` |
| Baris disorot | `#1F2327` | `#E9EBED` |
| Baris terpilih | `#272C31` | `#DFE3E6` |
| Garis pemisah | `#2A2F34` | `#D8DCE0` |
| Teks utama | `#E8EAEC` | `#1B1F23` |
| Teks kedua | `#A0A7AE` | `#535B63` |
| Peringatan | `#E0A84B` | `#815400` |
| Bahaya | `#EC827D` | `#B3261E` |

- Tombol utama: latar warna teks utama, tulisan warna latar. Tidak ada warna aksen aplikasi.
- Fokus keyboard: garis 2px warna teks utama.
- Teks di tabel ini sudah dihitung: kontrasnya minimal 5:1 di latar panel daftar, utama, dan baris terpilih.

### Warna akun (sama di kedua mode, inisial putih)

`#2F6FB0` `#1E7F74` `#3F7D3A` `#86681A` `#B0561F` `#B23B3B` `#A83E72` `#7A4FB5` `#4F5BB5` `#5F6B76`

Inisial putih di atasnya berkontras minimal 4,8:1.

### Huruf

- Huruf bawaan sistem (`system-ui`). Tidak ada berkas huruf yang dibundel.
- Nama akun 14px tebal 600. Teks biasa 14px. Status 12px. Judul keadaan kosong 18px tebal 600.

### Jarak dan bentuk

- Kelipatan 4px: 4, 8, 12, 16, 24, 32.
- Sudut: baris dan tombol 8px, dialog 12px, avatar bulat.
- Target klik minimal 32×32px.
- Tanpa bayangan, kecuali menu.

### Ikon

- Buatan sendiri, SVG garis 1,5px pada bidang 20px.
- Daftar: akun, proyek, keputusan, VPN, pengaturan, kunci, tambah, cari, filter, sematan, folder, titik tiga, muat ulang, segitiga peringatan, bulan, tutup.

### Agar tetap ringan

- Tanpa pustaka komponen, berkas huruf, gambar, atau bayangan kabur.
- Animasi hanya cincin memuat (tanda Bekerja berupa titik diam). Cincin diam kalau sistem meminta gerak dikurangi.

## 4. Keadaan khusus

### Belum ada akun

Panel daftar hanya berisi tombol `+`, rel tetap tampil. Area kanan:

> **Belum ada akun**
> Tambahkan akun, lalu login di halaman Muse. Aplikasi ini tidak meminta atau menyimpan password.
> [ Tambah akun ]

### Tambah akun

Dialog satu kolom: **Nama akun**. Tombol **Tambah** dan **Batal**. Setelah itu halaman login muse.ai terbuka.

### Memuat

Area kanan: avatar akun, cincin, dan "Membuka Kerja…". Setelah 15 detik tambah teks "Lebih lama dari biasanya" dan tombol **Muat ulang**.

### Error

| Kejadian | Judul | Tombol |
| --- | --- | --- |
| Halaman gagal dimuat | Halaman Muse gagal dimuat | Coba lagi |
| Halaman berhenti bekerja | Halaman akun ini berhenti | Buka ulang |
| VPN sedang menyambung | Menyambungkan VPN… | Buka VPN |
| VPN gagal | VPN tidak tersambung, halaman diblokir | Coba lagi, Matikan VPN |

- Layar halaman menyebut nama akun dan "Akun lain tidak terpengaruh". Rincian teknis ada di **Lihat detail**.
- **Matikan VPN** menjelaskan bahwa IP asli akan terlihat, lalu meminta konfirmasi.
- Penolakan login dari penyedia tampil di halaman mereka. Aplikasi tidak bisa mengubahnya.

### Akun tidur

Area kanan: avatar pudar dan ikon bulan.

> **Toko sedang tidur**
> Login tetap tersimpan.
> [ Bangunkan ]

Klik akun tidur hanya membuka layar ini, supaya RAM tidak terpakai tanpa sengaja.

Kalau batas berjalan penuh, akun yang paling lama tidak dibuka ditidurkan otomatis, dan panel daftar memberi tahu namanya. Akun yang disematkan, sedang bekerja, atau menunggu izin dilewati. Kalau tidak ada yang bisa ditidurkan: dialog "5 akun sedang berjalan" dengan pilihan akun untuk ditidurkan atau menaikkan batas.

### Hapus akun

> **Hapus akun "Toko"?**
> Login dan data akun ini di komputer ini ikut terhapus. Akun Muse-nya tidak terhapus.
> [ Batal ] [ Hapus ]

### Pengaturan, kunci, dan pemberitahuan

- **Pengaturan:** batas akun berjalan (bawaan 5), folder unduhan, cadangan (ekspor dan pulihkan), kunci aplikasi (password dan kunci otomatis), tema.
- **Layar kunci:** menutupi seluruh jendela, hanya isian password kunci aplikasi.
- **Cadangan:** dialog menyebut bahwa login akun tidak ikut dicadangkan.
- **Izin mikrofon atau kamera:** dialog berisi akun dan situs: Sekali, Selalu, Blokir.
- **Peringatan:** kalau enkripsi tidak tersedia, pita kuning tampil di VPN dan Pengaturan.

## 5. Pertanyaan untukmu

1. **Tema:** cukup mengikuti sistem, atau perlu pilihan otomatis, terang, dan gelap? Usul saya: sediakan pilihan, fungsinya sudah ada.
2. **Warna akun:** otomatis saja, atau bisa kamu ganti?
3. **Bahasa antarmuka:** Indonesia saja, atau Indonesia dan Inggris?
4. **Bawaan Muse Deck di luar daftar fitur:** perlu pemberitahuan dan suara, ikon baki, pintasan global, zoom, tombol mundur/maju/beranda, isi email otomatis, atau "hapus login tanpa hapus akun"? Sebelum kamu pilih, semuanya tidak saya tampilkan.
5. **Ikon aplikasi:** sudah ada ide, atau mau saya usulkan?

## 6. Pilihan sementara di tahap 2

Bagian 5 belum dijawab subri. Sampai dijawab, yang dipakai:

- Tema mengikuti sistem, tanpa tombol pilihan.
- Warna akun otomatis.
- Antarmuka berbahasa Indonesia.
- Tidak ada bawaan Muse Deck lain.

Yang sengaja belum tampil karena bagian tahap 3 sampai 6: cari, filter, sematan, folder, tidurkan, proyek, keputusan, panel VPN, pengaturan, status agen, dan token. Rel baru berisi ikon Akun.

## 7. Gaya playful (tahap 2, sesudah masukan subri pada 0.1.1)

Menggantikan bagian 3 dan 4 soal avatar, warna akun, sudut, dan animasi. Susunan layar dan alur tetap.

- **Karakter akun** digambar sendiri dengan SVG (`src/creature.ts`): 6 bentuk, 3 jambul, mata besar, tepi berbulu halus. Bentuk dan jambul dari id akun, warna dari `colorIndex`.
- **Inisial** tampil sebagai label kecil hanya saat panel sempit; saat lebar, namanya sudah terbaca.
- **Ekspresi:** senang (aktif), mata ke atas (memuat), melirik (menunggu VPN), mata terpejam menahan (gagal atau berhenti), tidur, bingung (perlu login), sedih (dialog hapus). Teks status selalu tetap ada.
- **Karakter besar** di layar kosong, memuat, VPN, gagal, berhenti, tidur, dan dialog tambah, ganti nama, hapus. Dialog "Matikan VPN" sengaja polos.
- **Warna akun:** `#3B9DFF` `#14C2A8` `#5CCB5F` `#F7B918` `#FF8A34` `#FF5D5D` `#FF6DB3` `#A974FF` `#6F7DFF` `#8EA2BD`.
- **Sudut** lebih bulat: tombol dan baris 18px, dialog 24px.
- **Gerak** sekali jalan saat disorot, dipilih, atau akun baru. Tiga titik berwarna hanya bergerak selama memuat atau menyambung. Semua diam kalau sistem meminta gerak dikurangi.


## 8. Tahap 3: tidur, cari, sematan, folder, proyek

Menggantikan bagian 2, 4, dan 6 kalau berbeda.

### Rel dan area kanan

- Rel: **Akun**, **Proyek**, dan **Pengaturan** (di bawah). Keputusan dan VPN belum ada.
- Proyek dan Pengaturan tampil di seluruh area kanan, dan halaman Muse disembunyikan. Daftar akun tetap di kiri; memilih akun kembali ke halaman Muse.

### Daftar akun

- Atas: tombol folder baru dan tambah akun, kotak **Cari akun atau folder**, lalu filter **Semua, Berjalan, Tidur, Perlu login**.
- Urutan: **Disematkan**, folder (bisa dilipat), lalu **Lainnya**. Akun tersemat hanya tampil di Disematkan.
- Saat mencari atau menyaring, folder dibuka semua. Tanpa hasil: karakter kecil, "Tidak ada hasil", dan **Tampilkan semua**.
- Menu akun: Tidurkan/Bangunkan, Sematkan, Pindah ke folder, Ganti nama, Muat ulang, Hapus. Menu folder: Ganti nama, Naikkan, Turunkan, Hapus folder. Seret belum ada.
- Panel sempit (di bawah 1000px): tombol kaca pembesar melebarkannya untuk mencari; memilih akun menyempitkannya lagi. Selama sempit, saringan tidak dipakai.

### Akun tidur dan batas

- Klik akun tidur hanya membuka layar tidur. Layar ini didahulukan dari layar VPN.
- Batas penuh: satu dialog "N akun sedang berjalan". Pilihan naikkan batas di atas, lalu akun berjalan dengan tanda sedang bekerja, menunggu izin, disematkan, atau menunggu chat baru. Tidak ada yang terpilih sejak awal. **Batal** tidak mengubah apa pun, dan isian nama atau judul dikembalikan.
- Pengaturan: batas 1 sampai 50, catatan sekitar 360 MB RAM per akun, dan **Tidurkan semua yang lain**.

### Proyek

- Kartu per proyek: **Chat baru**, **Simpan chat terbuka**, **Tambah tautan**, daftar chat (label dan status), lalu catatan keputusan.
- Chat yang akunnya sudah dihapus tidak bisa dibuka; tersedia **Pilih akun lain**.
- Selama menunggu chat baru, pita di header dan halaman Proyek menampilkan tombol **Batal**.
- Menghapus folder, proyek, chat, atau catatan langsung jalan, dengan **Urungkan** selama 10 detik.

**0.1.3:** setiap Simpan batas memberi tanda "✓ Tersimpan" di dekat tombol (dibacakan sekali), hilang saat angka diketik atau ada aksi lain. Pengaturan menampilkan "N dari M akun berjalan"; kalau N lebih besar dari M, alasannya dijelaskan.

## 9. Tahap 4: VPN dan privasi (versi 0.2.0)

- **Rel:** tombol VPN (perisai) di antara Proyek dan Pengaturan. Selama VPN dipakai ada penanda dengan bentuk berbeda: ✓ bulat (tersambung), … (menyambung), ! kotak (gagal), disertai nama tombol "VPN, …".
- **Halaman VPN:** kartu saklar besar dengan status, lalu alamat IP (periksa ulang, uji kebocoran), lalu daftar profil (Pakai, menu ganti nama/impor ulang/hapus, impor berkas atau tempel teks). Mematikan selalu lewat konfirmasi.
- **Privasi:** berada di Pengaturan, bukan di halaman VPN. Isinya "Yang dilihat situs sekarang", pilihan zona waktu, bahasa, dan lokasi dengan tombol Terapkan, lalu daftar izin mikrofon/kamera. Lokasi asli diberi peringatan dan konfirmasi.
- **Izin mikrofon/kamera:** dialog antre, tidak menimpa dialog lain. Fokus awal di judul, Escape berarti belum memutuskan.
- **Bilah atas:** tombol Kembali di kiri nama akun.
- **Konfirmasi:** setiap tindakan menampilkan "✓ …" di halaman atau pemberitahuan singkat.

## 10. Tahap 5 (0.3.0): token, status agen, kotak keputusan, izin otomatis

**Token mingguan.** Baris akun menampilkan `Token 62% · +5 jt` (sisa = 100 − terpakai). Panel ringkas hanya angkanya di bawah avatar. Tidak ada angka = tidak ditampilkan, bukan 0%. Lewat 7 hari ditandai "angka lama". Umur angka dan petunjuk "buka Settings › Usage" ada di tooltip baris dan di kartu akun.

**Status agen.** Selalu berupa perkiraan: "Tampaknya bekerja" (tiga titik), "Tampaknya selesai" (✓), "Tampaknya minta izin" (!), "Mungkin macet" (?). Tidur, VPN, gagal, dan perlu login didahulukan.

**Kotak keputusan.** Tombol rel di bawah Akun, dengan jumlah yang menunggu. Isinya hanya kartu yang butuh keputusan; lihat 10.1.

**Izin otomatis.** Di halaman yang sama, satu kartu per akun: saklar (bawaan mati), token, lipatan "Tidak ditanya lagi" dengan "Hapus", riwayat dengan "Kosongkan riwayat". Pertama kali menyalakan selalu lewat peringatan. Akun yang menyala ditandai petir ungu di avatar, chip di header, garis ungu di kartu, dan ringkasan nama akun. Menu akun: "Token dan izin otomatis".

### 10.1 Izin otomatis "semua diizinkan" (0.3.3)

- **Selama menyala** semua kartu ditekan sendiri. Yang ditanyakan hanya: uang, sensitif (sandi, kode, hapus, syarat), jaringan (komputer lain), dan kartu tidak terbaca.
- **Kartu di Kotak keputusan:** teks utuh (teks biasa), alasan, "Buka akun", dan "Izinkan" hanya untuk sensitif dan jaringan, dengan keterangan "Permintaan yang sama tidak akan ditanya lagi." Uang dan tidak terbaca dijawab di halaman Muse. Menolak juga di sana.
- **Sesudah saklar dinyalakan** di akun yang menunggu izin, hanya kartu yang butuh keputusan yang muncul sebagai dialog, satu per satu. Fokus awal "Nanti saja". Dialog menutup sendiri kalau kartunya hilang atau berubah, izin mati, akun tidur, atau aplikasi terkunci. Pesan "Kartunya belum terbaca" hanya muncul kalau 5 detik lewat tanpa kartu, tanpa riwayat baru, dan akunnya masih menunggu izin.
- **Riwayat:** "otomatis", "pernah kamu izinkan", "kamu izinkan" (label lama "dipercaya" tetap terbaca).
- **Posisi baca:** saat halaman digambar ulang, isi yang sedang dilihat (diutamakan yang di bawah penunjuk) tetap di tempatnya.

### 10.2 Nama akun bawaan (0.3.3)

Dialog "Tambah akun" sudah berisi nama bawaan ("Account 4") yang terpilih, jadi bisa langsung diganti atau dikirim apa adanya. Kosong juga boleh.

## 11. Tahap 6 (0.4.0): pengaturan, kunci, cadangan, ikon

Menggantikan "Pengaturan, kunci, dan pemberitahuan" di bagian 4.

- **Pengaturan**, urut: Akun berjalan, Jendela dan pemberitahuan (ukuran halaman Muse 50–150%, pemberitahuan komputer, tetap berjalan saat jendela ditutup), Folder unduhan, Kunci aplikasi, Cadangan, Privasi, Izin mikrofon dan kamera, Hapus semua data (bergaris merah). Tidak ada pilihan tema atau bahasa.
- **Layar kunci:** menutupi seluruh jendela; karakter tidur, kotak password dengan "Lihat", "Buka kunci", "Lupa password?". Isi aplikasi disembunyikan dan tidak terjangkau Tab maupun pembaca layar, dialog ditutup, pemberitahuan dibuang. Dialog yang datang selama terkunci menunggu sampai dibuka.
- **Lupa password:** dua konfirmasi (apa yang hilang, lalu "Hapus semua data sekarang?") sebelum menghapus.
- **Hapus semua data** (layar kunci dan Pengaturan): tombol merah baru aktif setelah mengetik HAPUS (huruf besar atau kecil). Selesai menghapus: kembali ke halaman akun dengan pemberitahuan.
- **Dialog berbahaya:** klik atau Enter pada tombol konfirmasi diabaikan selama 600 ms sejak tampil, dan Enter yang ditahan tidak dihitung.
- **Tanda "✓ tersimpan" di Pengaturan:** satu tempat di baris judul "Pengaturan", yang tetap terlihat saat digulir. Saklar dan pilihan tidak pernah bergeser.
- **Password di dialog:** tersembunyi dengan "Lihat"; password baru diketik dua kali; password kunci yang pendek dari 10 huruf atau hanya angka diperingatkan, tidak dilarang. Kotak dikosongkan setelah dikirim atau ditutup.
- **Cadangan:** lokasi berkas tampil di kartu Cadangan, plus jumlah profil VPN yang rahasianya tidak ikut. Memulihkan: pilih berkas, password, ringkasan isi dan nama akun yang akan dihapus, baru "Pulihkan". Batal di jendela pilih tidak menampilkan apa-apa.
- **Ikon aplikasi:** `ikon/ikon.svg` dan `ikon/ikon-1024.png` (transparan): tiga karakter akun, biru di depan, merah muda dan kuning di belakang. Gambar sendiri.
