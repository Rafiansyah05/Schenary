# Progres

| Tahap | Isi | Status |
|---|---|---|
| 1 | Database, login, CRUD tugas, teks ke AI ke tugas | Kode selesai, menunggu uji dengan login dan DeepSeek asli |
| 2 | Scheduler, layar Hari Ini, Jadwal, Atur, dan pengaturan awal | Kode dan tes otomatis selesai, menunggu uji dengan login dan DeepSeek asli |
| 3 | VN dan jawaban suara | Kode dan tes otomatis selesai, menunggu uji dengan suara dan Azure asli |
| 4 | PWA, push, reschedule, notifikasi bertingkat, SSE, Docker, panduan deploy | Kode dan tes otomatis selesai, menunggu deploy dan uji di HP |
| 5 | Kecepatan dan biaya | Kode dan tes otomatis selesai, biaya asli menunggu pemakaian DeepSeek |
| 6 | Pulau Tauri | Kode dan tes otomatis selesai, menunggu alamat web asli dan uji harian |

Semua tahap sudah ditulis. Berikutnya: uji harian dengan akun, suara, dan HP asli, lalu deploy.

## Catatan tahap 1

- Migrasi `0001_init.sql` diterapkan ke proyek Supabase Singapura (`ap-southeast-1`) pada 23 Desember 2026. Proyek lama di `eu-west-1` tidak dipakai lagi.

## Catatan tahap 2

- Tes: 53 tes unit, 19 tes integrasi (Postgres lokal dan Supabase asli), 27 langkah di Edge dengan login dan AI tiruan pada lebar 320, 380, 768, dan 1366 px.
- Endpoint tambahan di luar tabel PRD: `POST /v1/tasks/{id}/schedule`, untuk menjalankan pilihan di F6.5.
- `PATCH /v1/tasks/{id}` sekarang membalas jawaban berisi kalimat dan jadwal, bukan hanya tugas.

## Catatan tahap 3

- Tes: 63 tes unit, 32 tes integrasi, 12 langkah browser dengan mikrofon dan Azure tiruan. Kunci dan wilayah Azure asli sudah dicek lewat daftar suara, tanpa memakai kuota.
- Tes integrasi lokal kadang gagal di putaran pertama (server tiruan tidak terjawab, waktunya 20 detik, bukan 10), lalu lolos di putaran berikutnya. Dugaan: pemindai antivirus. Belum terbukti.
- API butuh `ffmpeg` di komputer yang menjalankannya. Image Docker sudah memasangnya.
- `POST /v1/messages/voice` membalas `heard` (teks yang terdengar) bersama jawaban. Kalau AI gagal, `heard` tetap dikirim supaya tidak perlu merekam ulang.
- Tombol Perbaiki menghapus tugas baru dari VN itu, lalu mengirim teks yang sudah diperbaiki.
- Cache suara ada di memori API, 64 kalimat terakhir, dan hilang saat API dinyalakan ulang.

## Catatan tahap 4

- Tes: 61 tes unit, 25 tes integrasi, 27 langkah browser tahap 2, dan 9 langkah browser tahap 4. Tes yang butuh database juga lolos di Supabase asli.
- Push asli terbukti sampai ke Edge lewat layanan Microsoft dengan kunci tes. Android dan iPhone belum dicoba.
- Enkripsi push ditulis sendiri di `api/src/push.rs` karena crate `web-push` di PRD butuh OpenSSL. Hasilnya dicocokkan dengan contoh resmi RFC 8291.
- Pengingat yang jatuh di jam tenang digeser ke akhir jam tenang, atau dilewati kalau jadwalnya sudah lewat.
- API dipasang lewat Coolify memakai image buatan GitHub Actions (`.github/workflows/api.yml`). `docker-compose.yml` tetap ada untuk menjalankan tanpa Coolify.
- Langkah deploy ada di `docs/Panduan Deploy.md`.

## Catatan tahap 5

- JS awal (skrip di HTML, gzip) turun dari 180 KB ke 150 KB. Pustaka login dimuat hanya saat login atau sesi perlu diperbarui.
- Diukur di Edge dengan 4G lambat dan CPU 4x lebih pelan, server di laptop: kunjungan ulang sekitar 0,5 detik (target 1,5), kunjungan pertama sekitar 2,2 detik.
- Satu pesan lewat AI memakai sekitar 14 kueri. Dari laptop ke Supabase Singapura satu kueri sekitar 27 ms, jadi bagian database sekitar 0,4 detik. Waktu DeepSeek dan Azure asli belum diukur.
- `GET /v1/usage` membaca `ai_usage` dan sisa saldo DeepSeek (`/user/balance`, diingat 10 menit). Hanya saldo USD yang dibaca.
- Peringatan muncul saat biaya tercatat mencapai 75% dari biaya tercatat ditambah sisa saldo. Pemakaian kunci DeepSeek di luar Schenary tidak ikut tercatat.
- Harga DeepSeek di `api/src/ai/cost.rs` dicocokkan dengan dokumentasi resmi pada 24 Desember 2026. Libur Tiongkok tetap dihitung sebagai jam peak.

## Catatan tahap 6

- Aplikasi ada di `desktop/`, halamannya `/island` di web.
- Tes: 11 langkah di aplikasi Windows yang berjalan (ukuran, posisi, login, tombol, notifikasi, izin, satu jendela), ditambah klik mouse asli untuk buka, klik di luar, dan Esc.
- Perombakan 23 Desember 2026: input teks dan VN, tombol ikon, bisa dilipat ke tepi atas. Halamannya lolos 15 langkah di browser, tetapi aplikasi Windows dengan ukuran dan izin mikrofon baru belum dibangun dan belum diuji.
- Versi 0.1.1 (24 Desember 2026): tombol **Lihat jadwal** membuka daftar **Hari ini** dan **Besok**. Lolos 23 langkah di browser dengan data tiruan. Terpasang di laptop, tetapi belum dicoba dengan akun asli.
- Baris jadwal di pulau bisa dipilih, lalu dikerjakan, diselesaikan, atau ditunda tanpa menutup daftar. Jadwal lama yang terlewat tidak ditampilkan lagi. Lolos 11 langkah di browser dengan data tiruan.
- Saat teks lebih dari satu baris, pulau memakai bentuk yang lebih tinggi. Kolomnya tampil paling banyak 3 baris, sisanya digulir. Lolos 8 langkah di browser.
- Alamat web ditanam saat build lewat `SCHENARY_WEB_URL`, jadi installer dibuat ulang setelah web punya alamat tetap.
- Pulau menyala bersama Windows. Pendaftarannya ditulis installer lewat `desktop/installer.nsh`, dan dihapus oleh uninstaller bawaan Tauri.
- Installer disajikan web dari `web/public/unduh/Schenary.exe`, dengan tombol unduh di **Atur** yang hanya tampil di Windows.

## Rutinitas (24 Desember 2026)

- Tugas berulang per hari, diatur di **Tugas** lalu **Rutinitas**, atau lewat teks dan VN. Tidak ada di PRD.
- Tiap rutinitas membuat tugas biasa untuk hari ini sampai 6 hari ke depan. Worker menambah hari baru dan melepas hari yang sudah lewat.
- AI sekarang menerima jadwal tiap tugas, supaya "undur sejam" bisa dihitung.
- Migrasi `0002_routines.sql` diterapkan ke Supabase asli pada 24 Desember 2026.
- Tes: 69 tes unit, 40 tes integrasi, 11 langkah browser rutinitas, dan 23 langkah browser pulau. Semuanya di Postgres lokal dengan AI dan suara tiruan.

## Aturan penempatan baru (24 Desember 2026)

- Tugas baru ditempatkan mulai besok sampai H-3 sebelum deadline. Kalau tidak muat, hari ini dipakai dan jadwal lain yang longgar digeser. Jawabannya menyebut apa saja yang digeser.
- Jadwal terlewat dipindah pada putaran worker berikutnya (paling lama sekitar 15 detik) dan tidak tampil lagi di jam lamanya. Kuning hanya di hari deadline.
- Daftar jadwal di pulau bisa digeser ke tanggal mana pun dengan panah. Menekan nama harinya kembali ke hari ini. Mengklik baris yang sudah terpilih membuka form ubah.
- Jadwal bisa diubah dari pulau lewat **Ubah**, memakai form yang sama dengan web.
- Kolom tanggal dan jam dibatasi selebar layarnya. Lolos di Edge pada lebar 320 sampai 1280 px. Safari di iPhone belum dicoba.
- Tes: 74 tes unit, 41 tes integrasi, dan 14 langkah browser baru. Tes browser lama untuk tugas, jadwal, suara, pengingat, rutinitas, dan pulau juga lolos.
- Belum diuji: aplikasi pulau di Windows dengan form baru, dan DeepSeek asli dengan instruksi "kerjakan hari ini".

## Perlu diperhatikan

- Satu perjalanan bolak-balik ke database dari Indonesia sekitar 40 ms.

## Perbaikan pesan yang selalu gagal (25 Desember 2026)

- Permintaan rutinitas bulanan membuat pertanyaan tertunda yang tidak sah, lalu semua pesan sesudahnya ikut ditolak. Sekarang pertanyaan seperti itu ditutup dan pesannya dibaca ulang.
- Kegagalan AI dan suara memakai kode 503, supaya pesan aslinya tidak diganti Cloudflare.

## Rutinitas bulanan dan suara baru (25 Desember 2026)

- Rutinitas bisa bulanan, lewat pesan, VN, dan form. Tanpa jam berarti mulai 09.00.
- Suara balasan memakai Gadis HD dengan kecepatan -10%. Kalimatnya dibuat santai dan jamnya dibaca lisan.
- Skema: `supabase/migrations/0003_monthly_routines_and_voice.sql`.
- Belum diuji: DeepSeek asli untuk rutinitas bulanan, dan apakah suara HD masuk jatah gratis Azure.

CI/CD: setiap push ke `main` yang mengubah `api` memasang API sendiri lewat langkah `deploy` di `.github/workflows/api.yml`. Token Coolify hangus sekitar 25 Desember 2027.

## Jam aktif, tanggal mulai, dan zona waktu (29 Desember 2026)

- Jam aktif bisa lewat tengah malam, misalnya 13.00 sampai 01.00. Di luar itu semua jadwal ditolak.
- Tugas punya tanggal mulai yang terpisah dari deadline, bisa diisi lewat pesan, VN, dan form.
- Rutinitas punya pilihan Harian, Mingguan, dan Bulanan.
- Pulau punya panel Rutinitas dan Atur, dan form tugasnya memuat tanggal mulai.
- Tugas dengan deadline 23.59 tidak lagi disebut terlewat sejak pukul 00.00 hari itu.
- Zona waktu mengikuti perangkat, misalnya WIB ke WITA.
- Skema: `supabase/migrations/0004_active_hours_and_start_dates.sql`, diterapkan ke Supabase asli pada 29 Desember 2026.
- Tes: 92 tes unit, 48 tes integrasi, dan 16 langkah browser baru.
- Belum diuji: DeepSeek asli dengan instruksi baru, pulau di Windows, dan pindah zona di HP sungguhan.

## Jenis tugas di form (29 Desember 2026)

- Rutinitas terisi 31 hari ke depan, sebelumnya 7 hari, jadi hari yang jauh tidak lagi kosong.
- Form ubah tugas di web dan pulau punya Jenis: Tugas, Jadwal tetap, atau Rutinitas (Harian, Mingguan, Bulanan). Pindah jenis langsung menyusun ulang jadwal.
- Rutinitas bisa diubah untuk satu hari saja atau semua hari dari form yang sama.
- AI menyebut jenis tiap tugas, dan backend merapikan tanggalnya. Ralat seperti "itu bukan deadline" ikut terbaca.
- Tes: 94 tes unit, 50 tes integrasi, dan 8 langkah browser baru.
- Belum diuji: DeepSeek asli dengan instruksi baru dan pulau di Windows.
