# Design — Schenary

Prinsip: gelap, tenang, profesional. Sedikit teks. Satu layar, satu tujuan.
Warna mengikuti tampilan Yieldex (diambil dari screenshot).

## 1. Warna

```css
:root {
  --bg:          #010911;
  --surface:     #07131A;
  --surface-2:   #0D1C22;
  --border:      rgba(255,255,255,.08);
  --text:        #E5E5E7;
  --text-2:      #AEB9B5;
  --text-3:      #768680;
  --green:       #62C06A;
  --green-light: #99E39E;
  --green-grad:  linear-gradient(180deg,#92DE97 0%,#57B860 100%);
  --on-green:    #06200B;
  --warning:     #E8B65A;
  --danger:      #EF7A72;
}
```

`--surface`, `--warning`, `--danger`, dan `--on-green` adalah tambahan yang diselaraskan.

Aturan: hijau hanya untuk aksi utama, status aktif, dan selesai. Warna peringatan selalu disertai ikon.

## 2. Font

```css
font-family: Inter, -apple-system, BlinkMacSystemFont, "Segoe UI", sans-serif;
```

Muat Inter lewat `next/font` (self-host, tanpa request ke luar).

| Peran | Ukuran / tebal |
|---|---|
| Judul layar | 28px / 600, letter-spacing -0.02em |
| Judul tugas | 16px / 500 |
| Isi | 15px / 400 |
| Keterangan | 13px / 400, `--text-2` |

Angka jam memakai `font-variant-numeric: tabular-nums`.

## 3. Bentuk dan jarak
- Grid 4px; padding layar 20px; jarak antar kartu 12px.
- Radius: kartu 16px, tombol pil 999px, sheet 24px.
- Kartu: `--surface` + border 1px. Tanpa bayangan berat.
- Glow hijau tipis hanya di tombol mikrofon.

## 4. Navigasi
Tab bawah (desktop: sidebar kiri): **Hari Ini · Jadwal · Tugas · Atur**. Ikon Lucide.

## 5. Layar

### Pengaturan awal (sekali)
Tiga langkah, satu pertanyaan per layar:
1. Hari kerja: tujuh chip (Sen–Min).
2. Jam kerja: rentang mulai–selesai, tombol **+ Rentang**, opsi "Samakan semua hari".
3. Batas harian: penggeser 1–10 jam, default 5.

### Hari Ini
```
Rabu, 23 Des

┌─ Sekarang ───────────────┐
│ Laporan praktikum        │
│ 19.00 – 21.00            │
│ [ Kerjakan ]  [ Selesai ]│
└──────────────────────────┘

Berikutnya
  21.10  Review materi
  22.00  Balas email dosen

      [ ⌨ ]   ( 🎤 )
```

### Lembar percakapan (muncul setelah VN/teks)
Transkrip di kanan, jawaban di kiri dengan tombol putar ulang. Di bawahnya kartu "Dijadwalkan" dengan tombol **Ubah** dan **Batalkan**.

### Jadwal
Timeline harian, pemilih 7 hari di atas. Blok selesai diredupkan; blok terlewat bertepi `--warning`.

### Tugas
Daftar: Aktif / Selesai. Tiap baris: judul, deadline, tanda level bila pernah terlewat.

### Atur
Hari dan jam kerja, batas harian, jam sibuk rutin, jam tenang, suara balasan (Gadis, kecepatan, nada, **Coba suara**), notifikasi, pemakaian token.

## 6. Tombol mikrofon
Lingkaran 72px, `--green-grad`, ikon `--on-green`, posisi bawah tengah.

| Keadaan | Tampilan |
|---|---|
| Siap | Ikon mic |
| Merekam | Cincin berdenyut, durasi (maks. 0:60), tombol batal |
| Memproses | Spinner tipis |
| Menjawab | Gelombang kecil, ketuk untuk berhenti |

## 7. Bahasa antarmuka
Label 1–2 kata. Tanpa slogan, tanpa paragraf penjelas. Status kosong: "Belum ada jadwal."

## 8. Gerak dan kecepatan
- Transisi 150–200ms, hanya `transform` dan `opacity`.
- Skeleton, bukan spinner layar penuh.
- Tanpa animasi latar, 3D, atau gambar dekoratif.
- Hormati `prefers-reduced-motion`.

## 9. Kenyamanan dan aksesibilitas
- Target sentuh minimal 44px.
- Fokus keyboard terlihat (outline `--green-light` 2px).
- Perhatikan safe area iPhone (`env(safe-area-inset-bottom)`).
- Hanya tema gelap.

## 10. Pulau laptop (Tauri)

| Keadaan | Ukuran kira-kira | Isi |
|---|---|---|
| Diam | 260 × 36 | titik hijau, judul, jam |
| Melebar | 380 × 140 | judul, jam, mic, Kerjakan, Selesai |
| Terlewat | 260 × 36 | titik dan tepi `--warning`, berdenyut 3 kali lalu diam |

Bentuk kapsul, latar `--bg`, border 1px, menempel 8px dari atas. Esc atau klik di luar menutup.

## 11. PWA
`display: standalone`, `background_color` dan `theme_color`: `#010911`, ikon 192px, 512px, dan maskable.
