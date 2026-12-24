# PRD — Schenary

Asisten pribadi berbasis suara untuk tugas dan jadwal. Dipakai satu orang (pemiliknya), tidak dijual.
Versi 1.3, 23 Desember 2026.

## 1. Tujuan
Kirim VN, jadwal beres sendiri. Kalau tugas terlewat, Schenary mencarikan waktu lain dan makin gencar mengingatkan.

Ukuran berhasil:
- Dari selesai VN sampai jawaban teks muncul: di bawah 4 detik (target).
- Halaman utama tampil di bawah 1,5 detik pada kunjungan ulang (target).
- Saldo DeepSeek $2 bertahan berbulan-bulan.

## 2. Ruang lingkup

| Masuk v1 | Tidak masuk v1 |
|---|---|
| VN (utama) dan teks | Input foto/screenshot |
| Ekstraksi tugas, deteksi duplikat/perubahan | Multi-user, pendaftaran, pembayaran |
| Penjadwalan dan penjadwalan ulang otomatis | Google Calendar (bisa v2) |
| Jawaban suara atau teks | Aplikasi native di HP |
| PWA + push notification bertingkat | Mode offline penuh |
| Sinkronisasi HP dan laptop | |
| Pulau Tauri di laptop (tahap terakhir) | |

## 3. Fitur

### F0. Pengaturan awal (wajib saat pertama masuk)
Kamu mengisi:
1. **Hari kerja** (mis. Senin–Jumat).
2. **Jam kerja** tiap hari tersebut, boleh lebih dari satu rentang (mis. 09.00–12.00 dan 19.00–22.00).
3. **Batas tugas per hari** (default 5 jam).
4. Jam sibuk rutin (opsional).

Scheduler belum menjadwalkan apa pun sebelum ini selesai. Semua bisa diubah di menu Atur.

### F1. Voice note (utama)
- Satu tombol mikrofon besar di layar utama. Ketuk untuk mulai, ketuk lagi untuk kirim. Maksimal 60 detik (batas API speech-to-text yang dipakai); rekaman berhenti dan terkirim otomatis di detik ke-60.
- Alur: rekam (MediaRecorder) → backend (ubah ke WAV) → Azure speech-to-text → aturan → (DeepSeek bila perlu) → scheduler → jawaban.
- Transkrip ditampilkan dan bisa diperbaiki.
- Audio tidak disimpan setelah ditranskrip.
- Kalau ucapan tidak terbaca (transkrip kosong), Schenary minta diulang tanpa memanggil AI.

### F2. Teks
Kolom ketik di samping tombol mikrofon. Alurnya sama tanpa speech-to-text.

### F3. Format jawaban
1. Permintaan eksplisit menang: "jawab pakai suara" / "jawab pakai teks".
2. Kalau tidak diminta: VN dijawab suara (teks tetap tampil), teks dijawab teks.

### F4. Paham tugas
**Aturan dulu, AI belakangan.** Perintah berikut ditangani kode tanpa DeepSeek, hanya bila seluruh kalimat cocok:

| Contoh | Aksi |
|---|---|
| "selesai", "udah beres" | Tandai blok aktif selesai |
| "tunda", "nanti aja" | Snooze 30 menit |
| "hari ini ada apa", "besok ada apa" | Tampilkan jadwal |
| "jawab pakai suara/teks" (tanpa isi lain) | Ubah mode jawaban |

Selain itu, kalimat dikirim ke DeepSeek untuk **dibaca saja**. Semua eksekusi dilakukan backend.

Dari satu kalimat bisa keluar banyak tugas: judul, deadline, estimasi durasi, prioritas.
Tiap tugas diklasifikasi: `new`, `duplicate`, `update`, `subtask`, `done`, `cancel`.

### F5. Bertanya kalau kurang jelas
- Ditanyakan hanya bila memengaruhi jadwal (misalnya deadline tidak ada atau "besok" bisa dua arti).
- Satu pertanyaan per giliran, maksimal dua putaran. Setelah itu pakai asumsi wajar dan sebutkan.
- Durasi yang tidak disebut tidak ditanyakan: pakai default 60 menit.

### F6. Penjadwalan otomatis (backend, tanpa AI)
1. Ambil hari dan jam kerja, jam sibuk rutin (kuliah, dll), dan blok yang sudah ada.
2. Urutkan tugas: deadline terdekat, lalu prioritas.
3. Tempatkan di celah kosong pertama yang cukup, dengan jeda 10 menit.
   - Hanya di hari dan jam kerja.
   - Total tugas per hari tidak boleh melewati batas harian. Jika sudah penuh, pindah ke hari kerja berikutnya.
4. Tugas panjang dipecah (minimal 30 menit per blok).
5. Kalau tidak muat sebelum deadline: beri tahu dan tawarkan pilihan (tambah jam, lewati batas harian sekali, atau geser tugas lain). Jangan diam-diam melanggar batas.
6. Jam yang kamu sebut sendiri (`fixed_start`) tetap dipakai walau di luar jam kerja, asal tidak bentrok.

### F7. Penjadwalan ulang
- Saat blok berakhir tanpa ditandai selesai (tenggang 15 menit): blok jadi `missed`, `miss_count` naik, cari slot baru otomatis sesuai hari kerja, jam kerja, dan batas harian.
- Konfirmasi hanya diminta bila deadline terancam atau jadwal lain harus digeser.

### F8. Notifikasi bertingkat

| Kondisi | Level | Perilaku default |
|---|---|---|
| Belum pernah terlewat | 0 | 10 menit sebelum mulai |
| Terlewat 1 kali | 1 | 10 menit sebelum + saat mulai |
| Terlewat 2 kali | 2 | Sebelum, saat mulai, lalu tiap 15 menit (maks. 4) |
| Terlewat 3 kali atau lebih, atau deadline < 24 jam | 3 | Tiap 5 menit (maks. 10) sampai direspons |

- Membuka notifikasi menampilkan tiga tombol: **Kerjakan**, **Selesai**, **Nanti**.
- Kerjakan atau Selesai menghentikan rangkaian. Nanti menunda 30 menit, maksimal 2 kali per blok.
- Jam tenang 23.00–06.00 (bisa diubah atau dimatikan).

### F9. PWA
- Bisa diinstal (manifest, ikon, service worker).
- Web Push dengan kunci VAPID.
- iPhone: perlu iOS 16.4+ dan app harus ditambahkan ke Home Screen dulu.

### F10. Suara balasan (Gadis)
- Suara utama: Azure Speech `id-ID-GadisNeural`, dibuat di backend, sehingga sama di HP dan laptop.
- Setelan awal: kecepatan +40%, nada +50%. Ini padanan kasar dari setelan yang dipilih di Edge (1.4 dan 2); setel ulang dengan mendengarkan.
- Kalimat yang sama disimpan (cache) agar tidak dibuat ulang.
- Cadangan bila Azure gagal atau kuota habis: `speechSynthesis` perangkat.
- Paket Free F0: 500.000 karakter per bulan. Perkiraan pemakaian ±48.000 (20 balasan × 80 karakter × 30 hari).

### F11. Multi-perangkat
- HP (PWA) dan laptop memakai API, akun, dan database yang sama; CRUD bisa dari keduanya.
- Perubahan dikirim ke perangkat yang terbuka lewat Server-Sent Events (`/v1/events`), dibaca dengan `fetch` streaming agar bisa membawa header login.
- Menekan Selesai atau Kerjakan di satu perangkat menghentikan pengingat di semuanya.

### F12. Pulau laptop (Tauri, tahap terakhir)
- Jendela kecil tanpa bingkai, transparan, selalu di atas, di tengah atas layar. Target Windows.
- Diam: judul dan jam. Diklik: melebar, ada mikrofon, **Kerjakan**, **Selesai**. Terlewat: kuning.
- Memuat halaman `/island` dari Vercel; izin Tauri hanya untuk domain itu.
- Notifikasi desktop dari plugin notifikasi Tauri, dipicu lewat `/v1/events`. Aplikasi tetap hidup di tray.

## 4. Arsitektur

```
HP (PWA) ───────┐
                ├─HTTPS─> Cloudflare Tunnel ─> Rust API (server teman) ─> Supabase
Laptop (Tauri) ─┘                               ├─ speech-to-text (Azure)
                                                ├─ DeepSeek (deepseek-flash)
                                                ├─ text-to-speech (Azure)
                                                ├─ scheduler
                                                └─ worker notifikasi ─> Web Push / SSE
```

| Bagian | Pilihan |
|---|---|
| Frontend | Next.js (App Router), TypeScript, Tailwind, di Vercel |
| Backend | Rust: axum, tokio, sqlx, reqwest, web-push, jsonwebtoken, di server teman (Debian, Docker) |
| Database & login | Supabase (Postgres + Auth) |
| AI | DeepSeek API, model `deepseek-flash` |
| Speech-to-text | Azure Speech, `id-ID`, REST API audio pendek (resource yang sama dengan suara balasan) |
| Text-to-speech | Azure Speech, cadangan `speechSynthesis` |
| Laptop | Tauri |

### Hosting di server teman (sudah diizinkan)
- Backend jalan di Docker dengan `restart: unless-stopped`, hanya mendengarkan `127.0.0.1`.
- Akses dari luar lewat Cloudflare Tunnel, tanpa membuka port router. Alamat tetap (mis. `api.schenary.com`) butuh domain yang terdaftar di Cloudflare.
- CORS hanya mengizinkan domain Vercel milikmu.
- Admin server bisa membaca `.env`: pakai API key khusus schenary yang mudah dicabut.
- Kalau server, listrik, atau internet di sana mati, aplikasi dan notifikasi ikut berhenti.

Env backend: `DATABASE_URL`, `SUPABASE_URL`, `OWNER_USER_ID`, `DEEPSEEK_API_KEY`, `AZURE_SPEECH_KEY`, `AZURE_SPEECH_REGION`, `VAPID_PRIVATE_KEY`, `VAPID_PUBLIC_KEY`, `ALLOWED_ORIGIN`.

### Speech-to-text (Azure)
- Satu resource Speech (Free F0, wilayah `eastasia`) untuk VN ke teks dan suara Gadis.
- Chrome dan iPhone merekam dalam format berbeda (umumnya WebM dan MP4), sedangkan API ini hanya menerima WAV atau OGG. Backend mengubahnya dengan `ffmpeg` (dipasang di image Docker) menjadi WAV PCM 16 kHz mono.
- Permintaan: `POST https://{AZURE_SPEECH_REGION}.stt.speech.microsoft.com/speech/recognition/conversation/cognitiveservices/v1?language=id-ID`, header `Ocp-Apim-Subscription-Key` dan `Content-Type: audio/wav; codecs=audio/pcm; samplerate=16000`. Alamat ini belum diuji dengan resource-mu.
- Paket F0: 5 jam audio per bulan, 1 permintaan bersamaan (backend mengantre). Perkiraan pemakaian ±80 menit per bulan.

## 5. API

| Method | Path | Fungsi |
|---|---|---|
| POST | `/v1/messages/voice` | Kirim VN (multipart) |
| POST | `/v1/messages/text` | Kirim teks |
| GET | `/v1/today` | Data layar utama |
| GET | `/v1/schedule?from=&to=` | Jadwal |
| GET/PATCH/DELETE | `/v1/tasks[/:id]` | Kelola tugas |
| POST | `/v1/blocks/:id/{start,done,snooze}` | Aksi pada blok |
| POST/DELETE | `/v1/push/subscriptions` | Daftar perangkat |
| GET/PUT | `/v1/settings` | Pengaturan dan jam sibuk |
| POST | `/v1/tts` | Teks → audio |
| GET | `/v1/events` | Pembaruan antar perangkat (SSE) |

Semua endpoint memeriksa JWT Supabase (lewat JWKS) dan hanya menerima satu `OWNER_USER_ID`.

## 6. Kontrak AI

DeepSeek menerima teks, waktu sekarang (Asia/Jakarta), daftar ringkas tugas aktif, dan pertanyaan yang belum dijawab. Balasannya JSON:

```json
{
  "items": [
    {
      "action": "new",
      "task_id": null,
      "parent_id": null,
      "title": "Laporan praktikum",
      "due_at": "2026-12-25T23:59:00+07:00",
      "duration_min": 120,
      "priority": 2,
      "fixed_start": null
    }
  ],
  "question": null,
  "reply_mode": null
}
```

Backend memvalidasi JSON ini (serde). AI hanya membaca: ia tidak menulis ke database, tidak menentukan slot, dan tidak mengarang jawaban. Semua kalimat jawaban disusun backend dari templat dan hasil scheduler. `question` hanya diisi kalau ada info yang kurang.

## 7. Hemat token

Aturan:
1. **Matikan thinking mode.** Default-nya aktif dan menambah token keluaran.
2. Pakai `deepseek-flash`, bukan `deepseek-v4-pro`, dengan JSON output.
3. System prompt tetap dan ditaruh paling depan supaya kena cache.
4. Kirim maksimal 20 tugas aktif dan 4 pesan terakhir, bukan seluruh riwayat.
5. `max_tokens` 600. Jawaban tidak dibuat AI, jadi keluaran cukup JSON.
6. Selesai, Nanti, lihat jadwal, notifikasi, dan reschedule tidak memanggil AI.
7. Catat token tiap panggilan di tabel `ai_usage`; beri peringatan di 75% saldo.

Harga `deepseek-flash` per 1 juta token (dicek Desember 2026):

| | Off-peak | Peak |
|---|---|---|
| Input (cache hit) | $0.003 | $0.006 |
| Input (cache miss) | $0.15 | $0.30 |
| Output | $0.60 | $1.20 |

Jam peak: Senin–Jumat 08.00–11.00 dan 13.00–17.00 WIB (kecuali libur Tiongkok).

Perkiraan untuk $2 dengan 20 permintaan AI per hari, tiap permintaan 10–20 kata:

| Skenario per permintaan | Biaya | Total | Lama |
|---|---|---|---|
| Off-peak: 800 cache + 500 baru + 150 output | ±$0.00017 | ±12.000 | ±20 bulan |
| Sama, peak | ±$0.00033 | ±6.000 | ±10 bulan |
| Terburuk: 1.300 tanpa cache + 200 output, peak | ±$0.00063 | ±3.200 | ±5 bulan |

Input "baru" berisi kalimatmu (±20–40 token), waktu sekarang, dan daftar tugas aktif. Angka ini dari asumsi token, bukan pengukuran; cocokkan dengan tabel `ai_usage` setelah dipakai. Speech-to-text dan suara balasan (keduanya Azure) tidak memotong saldo DeepSeek.

## 8. Kebutuhan non-fungsional
- **Cepat:** tampilkan data cache dulu lalu segarkan; tanda "memproses" muncul seketika; JS awal di bawah 150 KB gzip (target).
- **Aman:** API key hanya di backend; pendaftaran Supabase dimatikan; RLS aktif.
- **Andal:** kalau AI atau speech-to-text gagal, teks/rekaman tetap ada di perangkat untuk dikirim ulang.
- **Zona waktu:** simpan UTC, tampilkan WIB.

## 9. Tahapan
1. Database, login, CRUD tugas, teks → AI → tugas.
2. Scheduler + layar Hari Ini dan Jadwal.
3. VN dan jawaban suara (Gadis).
4. PWA, push, reschedule, notifikasi bertingkat.
5. Rapikan dan ukur kecepatan serta biaya.
6. Pulau Tauri untuk laptop.

## 10. Uji terima
- Sebelum pengaturan awal selesai, tidak ada tugas yang dijadwalkan.
- Hari sudah mencapai batas → tugas baru masuk ke hari kerja berikutnya.
- "selesai" tidak menambah baris di `ai_usage`.
- "Besok sore kerjain laporan 2 jam" → satu tugas, terjadwal besok sore.
- "Deadline-nya jadi Jumat" → tugas lama diperbarui, bukan dobel.
- "Ingetin aku ngerjain itu" tanpa konteks → Schenary bertanya.
- Blok dibiarkan lewat → pindah otomatis, level notifikasi naik.
- Tugas diubah di HP → laptop yang terbuka ikut berubah.
- Selesai di HP → pengingat di laptop berhenti.
- Azure dimatikan → balasan tetap bersuara lewat perangkat.
- VN dari Chrome laptop dan dari iPhone sama-sama menjadi teks.
- Diuji di HP asli: instal, rekam, suara balasan, notifikasi saat app tertutup.
