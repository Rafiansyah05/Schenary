# Schenary

Asisten pribadi untuk tugas dan jadwal, satu pengguna. Sumber kebenaran: `docs/PRD.md`, `docs/Design.md`, `docs/Migrasi Database.md`. Status: `PROGRESS.md`.

## Perintah

| Tujuan | Folder | Perintah |
|---|---|---|
| Jalankan API (`127.0.0.1:8080`) | `api` | `cargo run` |
| Jalankan web (`localhost:3000`) | `web` | `npm run dev` |
| Format dan lint API | `api` | `cargo fmt --check` dan `cargo clippy --all-targets -- -D warnings` |
| Tes API tanpa database | `api` | `cargo test` |
| Tes API dengan database | `api` | `cargo test -- --include-ignored` |
| Jalankan pulau laptop (web dan API harus menyala) | `desktop` | `cargo run` |
| Buat installer Windows | `desktop` | `npx @tauri-apps/cli@2 build`, dengan `SCHENARY_WEB_URL` terisi |
| Lint dan build web | `web` | `npm run lint` dan `npm run build` |

Tes database memakai `DATABASE_URL` asli di dalam transaksi yang selalu dibatalkan. Tes DeepSeek dan Azure selalu memakai server tiruan.

## Aturan proyek

- Kerjakan satu tahap PRD bagian 9, lalu berhenti dan lapor.
- Tanpa komentar di kode, termasuk SQL.
- Secret hanya di `api/.env`, diisi pemilik. Jangan dicetak atau dicatat ke log.
- Setiap query wajib memfilter `user_id`, karena koneksi backend melewati RLS.
- Semua route di `routes::router` melewati `require_owner`.
- AI hanya membaca teks menjadi JSON (`api/src/ai/contract.rs`). Nomor tugas di prompt adalah urutan daftar, dipetakan ke UUID oleh backend.
- Kalimat jawaban disusun di `api/src/domain/reply.rs`, bukan oleh AI. Gayanya santai, dan `domain/spoken.rs` mengubah jam dan bulan menjadi cara baca lisan sebelum dikirim ke Azure.
- Jangan membalas dengan kode 502 atau 504, karena Cloudflare menggantinya dengan halamannya sendiri. Pakai 503.
- Kalau jawaban AI ditolak saat ada pertanyaan tertunda, `services::messages::handle` menutup pertanyaan itu lalu membaca ulang pesannya.
- `domain/` tidak menyentuh database atau jaringan. Waktu sekarang selalu dikirim sebagai parameter.
- Simpan UTC, tampilkan WIB.
- Setiap perubahan tugas, jadwal, atau pengaturan dimulai dengan `services::plan::begin`, yang mengambil kunci antrean per pemilik.
- Transaksi itu ditutup dengan `services::plan::commit`, yang menyusun ulang antrean pengingat. Jangan memakai `tx.commit()` langsung.
- `api/src/worker.rs` berjalan tiap 15 detik: mengirim pengingat dan memindahkan jadwal terlewat.
- `/v1/events` mengirim `changed` (data berubah) dan `notice` (pengingat untuk pulau).
- VN: `api/src/audio.rs` mengubah rekaman dengan `ffmpeg`, `api/src/speech.rs` memanggil Azure. Tes memakai server tiruan lewat `AZURE_SPEECH_BASE_URL`.
- Semua kolom input tugas memakai `web/components/composer.tsx`, dan percakapan memakai `web/lib/turns.ts`.
- Bentuk pulau di `web/lib/desktop.ts` harus sama dengan `Shape` di `desktop/src/main.rs`.
- Pulau hanya boleh memanggil perintah `shape` dan `remind` di `desktop/src/main.rs`. Perintah baru harus didaftarkan juga di `desktop/build.rs` dan di izin `open_island`.
- Di web, data dibaca lewat `lib/resource.ts` dan diubah lewat `lib/data.ts`, supaya semua layar ikut segar.
- Sesi login dibaca lewat `web/lib/auth.ts`. Pustaka `@supabase/auth-js` hanya boleh diimpor di sana secara dinamis, supaya JS awal tetap kecil.
- Logo memakai `web/components/logo.tsx`, bukan `next/image`.
- Perubahan skema lewat berkas baru di `supabase/migrations/`, jangan mengubah yang sudah diterapkan.
- Jangan akses atau deploy ke server teman.

## Tampilan

- Ikon digambar sendiri di `web/components/icons.tsx` dari balok, meniru blok jadwal. Jangan pakai pustaka ikon atau emoji.
- Hijau hanya untuk aksi utama, status aktif, dan selesai. Peringatan selalu disertai ikon.
- Target sentuh minimal 44px. Menu hanya menampilkan halaman yang sudah ada.

## Beda dari dokumen (sudah disetujui)

- `settings.reply_mode` dan `tasks.fixed_start` ditambahkan.
- Ikon buatan sendiri menggantikan Lucide.
- Tanpa Docker untuk pengembangan lokal.
- Pulau lebih besar dari Design.md bagian 10 dan punya bentuk terlipat. Ukurannya ada di `Shape::size` di `desktop/src/main.rs`.
- Pulau punya daftar jadwal per hari, bisa digeser ke tanggal mana pun (`web/components/agenda.tsx`), tidak ada di PRD. Baris yang dipilih tampil di atas bersama tombolnya.
- Rutinitas (`routines`) membuat tugas biasa untuk 7 hari dengan `routine_id`. Hari baru diisi `services::routines::extend`, dipanggil `plan::keep_up` dari worker. Menghapus satu hari berarti membatalkannya, supaya tidak dibuat ulang.
- Rutinitas bulanan memakai `routines.month_day` dengan `weekdays` kosong, dan tugasnya dibuat sampai 31 hari ke depan. Tanggal yang tidak ada di bulan itu jatuh di hari terakhirnya. Rutinitas tahunan belum ada.
- Suara balasan memakai `id-ID-Gadis:DragonHDLatestNeural`, bukan `id-ID-GadisNeural`. Suara HD mengabaikan nada, jadi pengaturan Nada tidak ditampilkan.
- Tugas ditempatkan mulai besok sampai H-3 sebelum deadline (`Planner::preferred`). Kalau tidak muat, dicari dari hari ini sampai deadline, lalu tugas lain yang jamnya bebas digeser tanpa bertanya. Tugas berjam tetap tidak pernah digeser, dan batas harian tetap berlaku. Menggantikan PRD F6.3 dan F6.5.
- Jadwal terlewat langsung dipindah tanpa tenggang 15 menit (PRD F7), dan blok `missed` tidak dikirim ke tampilan.
- Kuning untuk jadwal terlewat hanya muncul di hari deadline (`planner::is_last_chance`).
- Form ubah tugas (`web/components/task-form.tsx`) dipakai bersama oleh web dan pulau.
- Web Push ditulis sendiri di `api/src/push.rs`, bukan crate `web-push`.
