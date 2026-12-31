# Validasi 0.1.3

Versi 0.1.3 melepas RAM saat Anda memakai program lain dan menerbitkan rilis otomatis. Versi 0.1.2 memindahkan `start` ke ikon di pojok taskbar, melepas RAM tanpa minimize dan mengikutkan Studio yang baru dibuka. Versi 0.1.1 menambahkan pelepasan RAM fisik di Boost dan opsi `--keep-ram`. Versi 0.1.0 adalah rilis publik pertama. Angka pengemasan GLB di bawah berasal dari pengujian build internal sebelum penomoran ini.

## Hasil lokal

| Pemeriksaan | Hasil |
| --- | --- |
| Rust di Windows x64 | 30 tes lulus. Mencakup pemilihan target, jeda, pemulihan, batas opsi, hasil regresi, ambang RAM, GLB dan dua nama executable. |
| Node.js | 9 tes lulus. Termasuk perubahan biner, profil Luau LSP, penolakan sampel bias dan beban yang berpindah ke proses lain. Dua tes simulasi memeriksa argumen GitHub CLI dan penolakan verifikasi, tanpa menghubungi GitHub. |
| Format dan Clippy | Target Windows GNU x64 lolos dengan peringatan dianggap gagal. |
| Windows x64 | Kompilasi silang program rilis dan kompilasi tes. Biner lokal memakai target GNU. Workflow publik membangun ulang dengan toolchain Windows. |
| glTF Validator dari Khronos | Fixture bertekstur dengan dua nama gambar yang mengacu ke URI yang sama. Nol error, nol warning. |
| HTML lokal | Interaksi browser headless pada 390 dan 1360 piksel. Pemilih enam metrik, pemilih proses, slider, lebar konten dan error JavaScript diperiksa pada data sintetis. |
| Roblox Studio dan Windows nyata | Diuji 31 Desember 2026 pada Windows 11 build 26100, 8 CPU logis, RAM 10 GB, Studio 0.751. `normal`, `doctor`, `trace`, `boost` dan `start` berjalan. Pembacaan Windows terpisah memastikan EcoQoS dan prioritas memori aktif sekitar 8 detik setelah jendela diminimalkan, lalu pulih sekitar 1 detik setelah dibuka. |
| Ikon pojok taskbar | Diuji di Windows 11 dengan klik asli pada menu. Active, Release RAM now, Always on dan Quit bekerja. Studio yang dibuka setelah ikon aktif ikut otomatis. Ikon memakai sekitar 20 MB RAM. |
| Pelepasan otomatis 0.1.3 | Tanpa klik dan tanpa minimize. Studio di depan tanpa input turun dari 2.240 ke 191 MiB sekitar 35 detik setelah dibuka. Studio di belakang program lain turun dari 855 ke 149 MiB sementara mouse terus bergerak. |
| Pemasang satu baris | Diuji dengan server lokal. Memasang dan menyalakan ikon dalam sekitar 1 detik, menolak berkas dengan checksum salah dan tidak meninggalkan folder sementara. |
| Tanpa minimize | Studio tetap terlihat. RAM turun dari 2.401 ke 115 MiB, lalu 420 MiB setelah 15 detik. RAM bebas naik dari 1.187 ke 2.475 MiB. |
| Pelepasan RAM fisik | Map 4.837 part turun dari 2.135 ke 443 MiB dan RAM bebas naik dari 625 ke 1.960 MiB. Map 10.066 part turun dari 2.454 ke 335 MiB. Jumlah objek, posisi, ukuran dan sidik script sama sebelum dan sesudah. Commit privat tidak berubah. |
| Kelancaran sesudah pelepasan | Dengan RAM bebas sekitar 1 GB, kamera berputar 50 FPS dengan frame terlama 35 ms, setara pembanding tanpa pelepasan. Dengan RAM bebas di bawah 200 MB, jeda pertama mencapai 1 sampai 2 detik. |
| CPU editor yang diminimalkan | Tidak terlihat penghematan. 0,33 dan 0,27 detik CPU per detik tanpa Boost, 0,27 dan 0,29 dengan Boost. |
| Belum diuji | Masuk Windows dengan Always on aktif, `bench` dengan dua editor, plugin pihak ketiga, PC lain dan pemakaian berjam-jam. |
| GitHub Actions | Workflow Windows x64 [lulus pada commit 2d00c57](https://github.com/FreezyleAlva/RobstuRust/actions/runs/52895017118). |
| Rilis dan attestation | Workflow rilis v0.1.0 [lulus](https://github.com/FreezyleAlva/RobstuRust/actions/runs/52897278219). Paket dari halaman rilis dijalankan lewat npx di Windows x64. `--version`, `--verify` dan `doctor` berhasil. |

### Pengemasan GLB saja

Fixture sintetis berisi buffer inline 24 MiB dan 48 referensi ke PNG lokal yang sama. Ini uji pengemasan, di luar Roblox Studio. Pengujian Linux x64 memakai build release, satu pasangan pemanasan dan tujuh pasangan terukur dengan urutan dibalik bergantian. Waktu CPU menjumlahkan waktu user dan kernel, bukan durasi dinding.

| Median | Purwarupa | Build internal terbaru |
| --- | ---: | ---: |
| Waktu CPU pengemasan | 743,95 ms | 106,82 ms |
| Puncak RSS | 65,06 MiB | 65,07 MiB |
| Ukuran keluaran | 72,05 MiB | 25,00 MiB |

Puncak RAM praktis sama. Pengulangan URI memberikan keuntungan ukuran khusus pada fixture ini. Hasil tidak memprediksi map biasa, FPS atau pemakaian RAM Studio. Reproduksi dengan dua biner release Linux yang dibangun dari versi masing-masing.

```bash
python3 tools/qa/bench_glb.py /path/to/v1/robsturust /path/to/v2/robsturust
```

## Jalankan tes dari source di Windows

```powershell
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo build --locked
npm.cmd ci --prefix tools/qa --ignore-scripts
node tools/qa/verify.mjs
npm.cmd run build
npm.cmd test
npm.cmd run verify
npm.cmd pack --ignore-scripts
npx.cmd --yes .\robsturust-0.1.3.tgz --verify
npx.cmd --yes .\robsturust-0.1.3.tgz normal --dry-run
```

## Matriks verifikasi di PC dengan Studio

Gunakan salinan proyek. Catat Windows, CPU logis, kapasitas RAM, versi Studio, resolusi, level Edit dan Play, plugin, durasi, kamera, kondisi cache dan status agen. Simpan pekerjaan sebelum setiap pembukaan ulang. Jangan terbitkan place yang dipakai untuk uji negatif.

1. **Peluncuran.** Jalankan doctor. Periksa identitas instalasi dan PID. normal tanpa argumen tambahan tidak boleh menambah proses saat sudah ada Studio. normal --new harus meneruskan permintaan membuka proses baru. Coba nama file place dengan spasi. Coba file palsu dengan nama yang cocok dan pastikan verifikasi gagal.
2. **Grafis dan plugin.** Catat Edit dan Play quality sebelum dan sesudah. Jalankan plugin populer di proyek, sunting keyframe dengan Animation Editor, periksa viewport dan material, uji impor serta ekspor yang tersedia. Periksa ulang setelah membuka ulang Studio. Tidak boleh ada perubahan nilai grafis atau plugin yang dinonaktifkan oleh alat.
3. **Map besar.** Tunggu pemuatan aset stabil. Rekam baseline 120 detik. Ulangi gerak kamera yang sama. Gunakan MicroProfiler untuk mengecek lonjakan frame time. Jika hanya ada satu editor yang terlihat, Boost harus melaporkan tidak ada perubahan.
4. **Beberapa jendela.** Buka dua editor terpisah. Minimalkan satu editor yang dipilih. Jalankan boost --pid dengan PID editor itu. Setelah jeda 8 detik periksa status. Buka kembali dan pastikan pemulihan. Ulangi dengan Ctrl+C saat ada kebijakan aktif. Pastikan sesi kedua ditolak. Ubah kebijakan sendiri di tengah sesi jika alat pengelolaan tersedia. Perubahan eksternal tidak boleh ditimpa.
5. **Play Test.** Jalankan start terlebih dahulu, lalu buat server dan dua klien. Semua PID baru harus tetap di luar daftar kandidat. Jalankan trace HTML, ulangi dua atau tiga siklus Play dan Stop, periksa input, replikasi, animasi dan stabilitas. Lakukan bench terpisah sesudah kondisi stabil. Mengganti jendela di tengah bench harus membatalkan perbandingan.
6. **Script Analysis.** Buat workspace eksternal pada folder skrip. Di berkas uji lokal yang tidak disinkronkan ke game, tulis dua baris berikut. Pastikan Luau LSP menampilkan kesalahan tipe. Hapus contoh setelah uji.

```luau
--!strict
local testValue: number = "wrong type"
```

7. **Biaya total.** Ikuti langkah trace dan compare di README. Ulangi minimal tiga pasangan dalam urutan bergantian. Catat median dan sebaran CPU Studio, CPU PC, RAM privat, RAM tersedia, pertumbuhan commit serta frame time. Jika perubahan lebih kecil dari variasi antarulangan, hasil belum meyakinkan.
8. **Rilis.** Tinjau commit yang ditag, cek bahwa checkout tidak memuat native atau .exe, jalankan workflow pada repo pemilik, lalu verifikasi attestation .exe dan .tgz dari luar paket. Tolak file yang telah diubah dan identitas workflow yang keliru.

Sebuah penghematan baru layak diumumkan setelah perbandingan berkali-kali pada pekerjaan yang sama menunjukkan manfaat, tanpa regresi kualitas, respons pengguna atau perilaku plugin.
