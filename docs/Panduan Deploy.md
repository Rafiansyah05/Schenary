# Panduan Deploy

Semua langkah di sini dijalankan oleh pemilik. Hasil akhirnya: web di Vercel, API di server teman lewat Coolify (panel web untuk memasang aplikasi), keduanya memakai HTTPS. HTTPS wajib supaya aplikasi bisa dipasang dan notifikasi bisa aktif di HP.

Yang dibutuhkan:

- Akun Vercel.
- Akun dan project di Coolify teman (`https://deploy.hafizfajar.com`).
- Alamat API `schenary-api.docsly.space`, sudah ditambahkan di Cloudflare pada tunnel `debian13-server`.
- Jenis prosesor server (`uname -m`). Image yang dibuat sekarang hanya untuk `x86_64`.

## 1. Web di Vercel

1. Unggah proyek ke repositori GitHub. Berkas `.env` tidak ikut karena sudah ada di `.gitignore`.
2. Di Vercel, pilih **Add New > Project**, lalu pilih repositori itu.
3. Isi **Root Directory** dengan `web`.
4. Isi Environment Variables:

| Nama | Isi |
|---|---|
| `NEXT_PUBLIC_API_URL` | `https://schenary-api.docsly.space`, tanpa garis miring di akhir |
| `NEXT_PUBLIC_SUPABASE_URL` | sama dengan `web/.env.local` |
| `NEXT_PUBLIC_SUPABASE_PUBLISHABLE_KEY` | sama dengan `web/.env.local` |
| `NEXT_PUBLIC_VAPID_PUBLIC_KEY` | sama dengan `VAPID_PUBLIC_KEY` di `api/.env` |

5. Tekan **Deploy**, lalu catat alamatnya, misalnya `https://schenary.vercel.app`.

Kalau nilai variabel diubah, web harus di-deploy ulang.

## 2. Image API

GitHub Actions membuat image setiap ada perubahan di folder `api` pada branch `main`, supaya server bersama tidak terbebani kompilasi. Berkasnya `.github/workflows/api.yml`. Urutannya: lint, tes, build, coba nyalakan image, lalu simpan ke:

```text
ghcr.io/rafiansyah05/schenary-api:latest
```

Setelah build pertama, pastikan package itu publik: GitHub > profil > **Packages** > `schenary-api` > **Package settings** > **Change visibility**. Image tidak berisi kunci rahasia.

## 3. Aplikasi di Coolify

1. Buka project, tekan **+ New**, pilih **Docker Image**.
2. Isi image `ghcr.io/rafiansyah05/schenary-api` dengan tag `latest`.
3. Isi **Ports Exposes** dengan `8080`.
4. Di **Domains**, isi `http://schenary-api.docsly.space`. Pakai `http`, karena HTTPS sudah ditangani Cloudflare dan tunnel meneruskan ke `http://localhost:80`. Kalau diisi `https`, halaman bisa terus dialihkan tanpa henti.
5. Di **Custom Docker Options**, isi:

```text
--cap-drop ALL --security-opt no-new-privileges:true --read-only --tmpfs /tmp:size=16m
```

6. Batasi memori 256 MB dan CPU 0,5.
7. Biarkan **Healthcheck** mati, karena image tidak berisi `curl`.

## 4. Variabel di Coolify

Isi semua nama yang ada di `api/.env`, dengan ketentuan:

- `ALLOWED_ORIGIN` diisi alamat Vercel, misalnya `https://schenary.vercel.app`, tanpa garis miring di akhir.
- `BIND_ADDR` tidak perlu diisi.
- **Build time** disetel ke **Not available during build**.
- **Interpolation** disetel ke **Literal**, supaya tanda `$` di password tidak berubah.
- Tekan **Lock** setelah nilainya benar. Pemilik server secara teknis tetap bisa membaca nilainya.

## 5. Jalankan

Tekan **Deploy**. Log harus berisi `server siap`. Tes dari laptop:

```bash
curl -i https://schenary-api.docsly.space/v1/tasks
```

Balasan `401` berarti API tersambung dan menolak orang yang belum login.

Matikan API di laptop setelah ini. Dua API yang menyala bersamaan aman untuk data, tetapi layar yang tersambung ke API berbeda tidak saling segar.

## 6. Pasang di HP

Android: buka alamat Vercel di Chrome, login, buka **Atur**, tekan **Pasang aplikasi**. Buka aplikasinya, lalu centang **Aktif di perangkat ini** di bagian Notifikasi.

iPhone (iOS 16.4 ke atas): buka di Safari, tekan **Bagikan**, pilih **Tambahkan ke Layar Utama**. Buka dari ikon di layar utama, login, lalu centang **Aktif di perangkat ini**.

## 7. Pulau di laptop

Setelah web punya alamat Vercel, buat installer dari folder `desktop` di PowerShell:

```powershell
$env:SCHENARY_WEB_URL = "https://schenary.vercel.app"
npx @tauri-apps/cli@2 build
Copy-Item target/release/bundle/nsis/*-setup.exe ../web/public/unduh/Schenary.exe
```

Push berkas itu, lalu unduh dari web: **Atur**, **Unduh untuk Windows**. Tombolnya hanya tampil di Windows. Untuk memperbarui, naikkan `version` di `desktop/tauri.conf.json` dan ulangi langkah di atas. Simpan hanya satu installer di folder `nsis` sebelum menyalin. Windows bisa menampilkan peringatan SmartScreen karena installer ini tidak ditandatangani.

Installer juga mendaftarkan pulau supaya menyala bersama Windows. Untuk mematikannya, buka **Task Manager**, tab **Startup apps**, lalu nonaktifkan **Schenary**.

Pulau mengirim notifikasinya sendiri. Kalau **Aktif di perangkat ini** juga dicentang di browser laptop yang sama, pengingat muncul dua kali, jadi pilih salah satu.

## Memperbarui

Setiap push ke `main` memasang keduanya sendiri. Web dibuat ulang oleh Vercel. API dites dan dibuat oleh GitHub Actions, lalu GitHub meminta Coolify memasangnya. API hanya dipasang ulang kalau isi folder `api` atau workflow-nya berubah.

Persiapan sekali saja:

1. Di Coolify, buka **Keys & Tokens**, **API Tokens**, lalu buat token dengan izin **deploy** saja. Kalau tersedia, batasi aksesnya ke schenary-api. Token hanya tampil sekali.
2. Buka aplikasi schenary-api, **Webhooks**, lalu salin **Deploy Webhook**.
3. Di repo GitHub, buka **Settings**, **Secrets and variables**, **Actions**, lalu buat dua secret: `COOLIFY_TOKEN` dan `COOLIFY_WEBHOOK`.

Kalau langkah `deploy` di tab **Actions** gagal, tekan **Redeploy** di Coolify. Perubahan skema database tetap dijalankan sendiri sebelum push.

## Kalau bermasalah

| Gejala | Periksa |
|---|---|
| Web menulis "Tidak tersambung ke server." | `ALLOWED_ORIGIN` harus sama persis dengan alamat Vercel |
| Alamat API membalas `502` atau `No available server` | Log aplikasi di Coolify, dan **Ports Exposes** harus `8080` |
| API mati terus | Log di Coolify menyebut nama variabel yang salah |
| Notifikasi tidak masuk | Izin notifikasi di HP, jam tenang, dan kunci VAPID web harus sepasang dengan API |

Untuk berhenti: tekan **Stop** di Coolify. Data tetap ada di Supabase.
