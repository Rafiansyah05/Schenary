# Panduan Deploy

Semua langkah di sini dijalankan oleh pemilik. Hasil akhirnya: web di Vercel, API di server teman lewat Docker, keduanya memakai HTTPS. HTTPS wajib supaya aplikasi bisa dipasang dan notifikasi bisa aktif di HP.

Yang dibutuhkan:

- Akun Vercel.
- Domain yang sudah terdaftar di Cloudflare, misalnya `contoh.com`.
- Izin dari pemilik server, dan Docker yang sudah terpasang di sana.
- Docker Desktop di laptop, untuk membuat image.

## 1. Web di Vercel

1. Unggah proyek ke repositori GitHub privat. Berkas `.env` tidak ikut karena sudah ada di `.gitignore`.
2. Di Vercel, pilih **Add New > Project**, lalu pilih repositori itu.
3. Isi **Root Directory** dengan `web`.
4. Isi Environment Variables:

| Nama | Isi |
|---|---|
| `NEXT_PUBLIC_API_URL` | `https://api.contoh.com`, tanpa garis miring di akhir |
| `NEXT_PUBLIC_SUPABASE_URL` | sama dengan `web/.env.local` |
| `NEXT_PUBLIC_SUPABASE_PUBLISHABLE_KEY` | sama dengan `web/.env.local` |
| `NEXT_PUBLIC_VAPID_PUBLIC_KEY` | sama dengan `VAPID_PUBLIC_KEY` di `api/.env` |

5. Tekan **Deploy**, lalu catat alamatnya, misalnya `https://schenary.vercel.app`.

Kalau nilai variabel diubah, web harus di-deploy ulang.

## 2. Cloudflare Tunnel

Tunnel menghubungkan server ke Cloudflare dari dalam, jadi tidak ada port router yang dibuka.

1. Di dashboard Cloudflare Zero Trust, buka menu Tunnels dan buat tunnel baru jenis Cloudflared.
2. Salin token yang muncul di perintah pemasangan (teks panjang setelah `--token`). Perintahnya sendiri tidak perlu dijalankan.
3. Tambahkan public hostname: `api.contoh.com`, jenis `HTTP`, alamat `api:8080`.

Quick Tunnel (`trycloudflare.com`) tidak cocok karena tidak mendukung SSE, jalur yang membuat semua layar ikut segar.

## 3. Image API

Image dibuat di laptop supaya server bersama tidak terbebani proses kompilasi.

Cek jenis prosesor server dengan `uname -m`. Kalau hasilnya `x86_64`, jalankan dari folder proyek di laptop:

```bash
docker build --platform linux/amd64 -t schenary-api ./api
docker save -o schenary-api.tar schenary-api
```

Kalau hasilnya `aarch64`, ganti `linux/amd64` menjadi `linux/arm64`.

## 4. Berkas di server

Buat folder `schenary` di server dengan isi:

```text
schenary/
  docker-compose.yml
  schenary-api.tar
  api/.env
  api/.env.tunnel
```

`api/.env` sama dengan yang di laptop, dengan dua syarat:

- `ALLOWED_ORIGIN` diisi alamat Vercel, misalnya `https://schenary.vercel.app`, tanpa garis miring di akhir.
- Nilai ditulis tanpa tanda kutip.

`api/.env.tunnel` berisi satu baris:

```text
TUNNEL_TOKEN=token dari langkah 2
```

Pemilik server bisa membaca kedua berkas ini. Batasi pembaca lain:

```bash
chmod 600 api/.env api/.env.tunnel
```

## 5. Jalankan

```bash
docker load -i schenary-api.tar
docker compose --profile tunnel up -d --no-build
docker compose --profile tunnel ps
docker compose logs api
```

Log API harus berisi `server siap`. Tes dari laptop:

```bash
curl -i https://api.contoh.com/v1/tasks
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
```

Installer ada di `desktop/target/release/bundle/nsis`. Windows bisa menampilkan peringatan SmartScreen karena installer ini tidak ditandatangani.

Pulau mengirim notifikasinya sendiri. Kalau **Aktif di perangkat ini** juga dicentang di browser laptop yang sama, pengingat muncul dua kali, jadi pilih salah satu.

## Memperbarui

Ulangi langkah 3, kirim `schenary-api.tar`, lalu jalankan langkah 5. Web diperbarui Vercel setiap ada push ke GitHub.

## Kalau bermasalah

| Gejala | Periksa |
|---|---|
| Web menulis "Tidak tersambung ke server." | `ALLOWED_ORIGIN` harus sama persis dengan alamat Vercel |
| Alamat API membalas `502` atau `1033` | `docker compose --profile tunnel logs tunnel`, dan alamat hostname harus `api:8080` |
| API mati terus | `docker compose logs api` menyebut nama variabel yang salah |
| Notifikasi tidak masuk | Izin notifikasi di HP, jam tenang, dan kunci VAPID web harus sepasang dengan API |

Untuk berhenti: `docker compose --profile tunnel down`. Data tetap ada di Supabase.
