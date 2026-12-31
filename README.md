# RobstuRust 0.2.1

**RobstuRust adalah add-on eksternal untuk Roblox Studio di Windows x64.** Alat pendamping ini berjalan sebagai proses Windows terpisah. Roblox Studio resmi harus sudah terpasang di PC. Tidak ada plugin RobstuRust yang perlu dipasang di tab **Plugins**.

RobstuRust dikembangkan secara independen dari Roblox Corporation. Anda tetap memakai editor asli untuk membuat animasi, mengimpor aset, menjalankan plugin dan melakukan Play Test. RobstuRust tidak mengganti mesin Studio, mengubah berkas program Studio, menurunkan kualitas grafis, atau menonaktifkan plugin.

**Status pratinjau.** RobstuRust dapat mengukur RAM dan CPU. Mode Boost hanya mengelola editor yang diminimalkan dan memenuhi syarat. Saat semua jendela terlihat, Boost tidak mengubah kebijakan Windows. Penghematan RAM dan CPU di Studio belum terverifikasi.

## Pilih satu file

| Tujuan | File | Cara pakai |
| --- | --- | --- |
| Langsung mencoba RobstuRust di Windows | **`robsturust-0.2.1.tgz`** | Paket npm berisi program Windows yang sudah dikompilasi. Jalankan lewat `npx` tanpa ekstraksi. |
| Mengedit kode, membangun sendiri atau mengunggah ke GitHub | **`RobstuRust-0.2.1.zip`** | Ekstrak source Rust, kode Node.js, tes dan workflow GitHub. ZIP ini tidak memuat `.exe`. |

Kedua arsip memuat versi yang sama. Perbedaan isi di atas khusus untuk distribusi RobstuRust.

### Langsung pakai dengan TGZ

Siapkan Node.js x64 versi 20 atau lebih baru. Rust tidak diperlukan. Untuk rilis publik, [verifikasi asal paket](#distribusi-dan-asal-build) sebelum menjalankannya. Buka PowerShell di folder yang berisi file TGZ, lalu periksa instalasi Studio.

```powershell
npx.cmd --yes .\robsturust-0.2.1.tgz doctor
```

Untuk mencoba Boost, buka Studio, minimalkan editor yang sedang tidak dipakai, lalu jalankan perintah berikut. Tekan Ctrl+C di konsol Rust untuk berhenti.

```powershell
npx.cmd --yes .\robsturust-0.2.1.tgz start
```

### Mengembangkan dari ZIP

Ekstrak ZIP dan buka PowerShell di folder RobstuRust yang memuat `package.json`. Siapkan Node.js x64 versi 20 atau lebih baru, Rust stable x64 dan linker Windows. Perintah build mengambil dependensi sesuai Cargo.lock.

```powershell
npm.cmd run build
npx.cmd . --verify
npx.cmd . doctor
```

Contoh berikutnya menggunakan `npx.cmd .` dari folder source. Jika memakai TGZ, ganti titik setelah `npx.cmd` dengan `.\robsturust-0.2.1.tgz`. Perintah `analysis` dan `compare` tersedia melalui Node.js. Perintah lain juga bisa dijalankan langsung dengan `robsturust.exe`.

### Jalur satu perintah setelah repo merilis versi ini

Dari checkout source yang sudah ditinjau, gunakan GitHub CLI terbaru yang terpasang di Program Files dan sudah login. Ganti OWNER dengan pemilik repo tepercaya. Perintah berikut memerlukan rilis terbit dengan tag v0.2.1.

```powershell
npx.cmd . --release OWNER/RobstuRust start
```

Mode ini memerlukan internet, tidak memerlukan toolchain Rust, dan hanya berjalan jika diminta. GitHub CLI mengambil robsturust.exe dari GitHub.com. Sebelum dipakai, biner harus lulus pemeriksaan repo, identitas workflow release.yml, referensi tag dan runner GitHub. Cache per repo dan versi berada di %LOCALAPPDATA%\RobstuRust\releases pada volume yang mendukung hard link. Setiap pemakaian memeriksa ulang attestation. Jika verifikasi gagal, tidak ada fallback ke biner lokal. Periksa source pemanggil secara terpisah. Perintah ini hanya memeriksa executable rilis.

## Skenario 1 · Map besar dan beberapa jendela

1. Buka editor seperti biasa. Minimalkan hanya editor yang sedang tidak digunakan. Biarkan server, klien tes, pengambilan gambar, ekspor dan animasi penting terlihat.
2. Jalankan `npx.cmd . start` sebelum memulai Play Test. Konsol Rust terpisah menjalankan Boost selama 30 menit. Proses Node dan npm pemanggil bisa selesai. Periksa pesan di konsol Rust. Untuk melihat semua keluaran dalam terminal semula, gunakan `npx.cmd . boost`.
3. Mulai Play Test. Proses Studio baru setelah pengambilan daftar awal tidak akan menjadi target. Biarkan klien yang ingin diamati terlihat. Gunakan `--pid` dengan PID editor dari `doctor` untuk membatasi target ke satu proses.
4. Buka kembali editor untuk mengembalikan kebijakan pada polling berikutnya. Tekan Ctrl+C di konsol Rust untuk mengakhiri sesi lebih awal. Jangan paksa tutup proses.

| Kondisi | Tindakan |
| --- | --- |
| Ada jendela yang terlihat, fokus tidak diketahui atau tidak ada jendela | Tidak menerapkan kebijakan. Pulihkan perubahan yang masih dikelola. |
| Seluruh jendela suatu kandidat diminimalkan terus selama 8 detik | Minta EcoQoS di Windows 11 atau LowQoS di Windows 10 jika tersedia. Windows menentukan penjadwalan. |
| RAM tersedia di bawah 15% | Hanya untuk kandidat yang sama, minta prioritas memori Below Normal. Kembali ke Normal ketika tersedia minimal 22% atau jendela terlihat. |
| Windows menolak akses, API tidak tersedia atau kebijakan sudah diatur | Tampilkan pesan. Hormati perubahan dari aplikasi lain. |
| Opsi tambahan `--idle-timers` | Minta Windows mengabaikan permintaan timer presisi tinggi di latar. Dapat mengubah ketepatan callback. Opsi ini mati secara default. |

Ambang 8 detik, 15% dan 22% adalah pilihan awal RobstuRust. QoS mengutamakan efisiensi energi dan dapat memperlambat tugas latar. Persentase CPU bisa tetap atau naik. Prioritas memori memberi petunjuk ke Windows untuk halaman memori yang masuk ke working set. Ini tidak membebaskan alokasi privat dan tidak memaksa pembuangan halaman. Berpindah jendela bisa terasa lambat bila halaman perlu dimuat ulang.

Boost memeriksa path instalasi yang ditandatangani, PID pada sesi Windows saat ini, relasi proses induk pada snapshot awal dan keadaan jendela. Proses yang induknya juga Studio pada snapshot dikecualikan. Deteksi ini tidak mengetahui peran editor, server atau klien secara pasti. Jangan minimalkan proses yang harus bekerja real-time. Beberapa tab dalam satu proses berbagi kebijakan. Proses yang dibuat setelah snapshot dapat direkam oleh trace tanpa menjadi target Boost.

Tidak ada perubahan kelas prioritas CPU, pembatas FPS, penangguhan proses, pembersihan paksa RAM atau perubahan pengaturan sistem permanen. Interval pemeriksaan sekitar 800 ms saat menunggu dan 200 ms saat kebijakan aktif. Windows dapat menunda pemeriksaan. Pemulihan dicoba saat Ctrl+C, saat proses selesai normal dan pada penutupan konsol. Jika alat dihentikan paksa, simpan pekerjaan lalu buka ulang proses Studio yang terdampak untuk membuat sesi baru.

### Uji Boost

Tunggu proses server dan klien stabil. Pilih satu editor terpisah yang boleh diminimalkan dan satu Studio lain yang terlihat. Hentikan sesi Boost sebelumnya. Jalankan perintah pertama, lalu fokuskan Studio dalam delapan detik. Jangan ganti fokus sampai kedua fase selesai. Setelah selesai, ulangi urutan terbalik.

```powershell
npx.cmd . bench --seconds 45 --out hasil-ab.json
npx.cmd . bench --seconds 45 --reverse --out hasil-ba.json
```

Setiap fase memiliki 10 detik persiapan. Hasil menunjukkan Boost dikurangi Normal. Uji berhenti saat proses, fokus atau status jendela berubah atau tidak ada kebijakan aktif. Peningkatan penggunaan sumber daya tetap ditampilkan. Cek jumlah sampel QoS dan memori yang benar-benar aktif. Bila nol, jangan atribusikan perubahan metrik ke kebijakan itu. Cek frame time dengan MicroProfiler. Angka CPU yang lebih rendah bisa berasal dari pekerjaan yang berjalan lebih lambat.

## Skenario 2 · RAM naik walaupun editor diam

`analysis` menyiapkan profil editor eksternal tanpa mengubah Studio. Jalankan dengan folder skrip milik proyek, bukan file .rbxl. Perintah ini juga bekerja dari checkout source yang belum dibangun.

```powershell
npx.cmd . analysis "D:\Proyek\MapBesar"
```

1. Pastikan skrip ada di disk. Untuk proyek Studio biasa, gunakan [Script Sync](https://create.roblox.com/docs/scripting/sync) pada skrip yang dipilih. Buat salinan lebih dulu. Jika sudah memakai Rojo, lanjutkan alur itu dan jangan pasang dua mekanisme sinkronisasi pada berkas yang sama.
2. Buka `RobstuRust.code-workspace` yang dibuat di folder tersebut dengan VS Code. Instal ekstensi rekomendasi [Luau Language Server](https://marketplace.visualstudio.com/items?itemName=JohnnyMorganz.luau-lsp). Workspace memilih platform Roblox dan memakai sourcemap yang tersedia. Bila ada default.project.json tanpa sourcemap, buat lewat Rojo jika diperlukan. Perintah tidak mengunduh editor, menjalankan generator, menimpa workspace, atau mengubah .vscode.
3. Verifikasi diagnostik di panel Problems dengan skrip lokal percobaan. Contoh uji negatif ada di TESTING.md. Tanpa sourcemap, referensi DataModel dapat kurang lengkap. Diagnostik eksternal dan Studio dapat berbeda.
4. Catat setelan awal Studio dan ambil rekaman awal. Jika analisis sudah mati, jangan menyalakannya hanya untuk memicu masalah. Bandingkan pada proyek yang aman dan sama. Jalankan setiap rekaman dari terminal, kembali fokus ke Studio sebelum jeda habis, lalu pertahankan fokus.

```powershell
npx.cmd . trace --delay 8 --seconds 120 --out awal.json
```

5. Jika gejala sesuai dan diagnostik eksternal sudah bekerja, cari **Enable Script Analysis** di Studio Settings. Matikan secara manual, simpan pekerjaan, lalu buka ulang Studio. Roblox membatasi akses ke properti ini. Profil tidak mengedit XML atau menjalankan skrip untuk mengubahnya. Jika opsi tidak tersedia pada build tersebut, pertahankan nilainya.
6. Ulangi dengan map, kamera, versi, plugin dan jumlah proses yang sama. Pertahankan VS Code dan LSP pada kondisi yang sama untuk mengisolasi pengaruh setelan. Untuk menilai biaya perpindahan seluruh alur kerja, lakukan juga satu pasang rekaman terpisah dengan VS Code hanya pada fase kedua.

```powershell
npx.cmd . trace --delay 8 --seconds 120 --out eksternal.json
npx.cmd . compare awal.json eksternal.json
```

7. Bandingkan CPU seluruh PC dan RAM tersedia bersama angka Studio. Pertumbuhan commit adalah selisih awal hingga akhir dalam MiB per menit. Nilai positif pada satu rekaman belum membuktikan kebocoran. Jika diagnostik hilang atau beban keseluruhan memburuk, kembalikan setelan awal dan buka ulang Studio. Profil eksternal hanya mengubah workspace yang baru dibuat.

`compare` mensyaratkan JSON trace stabil minimal 15 detik, durasi setara, jumlah proses tetap, satu Studio di depan, tanpa sampel hilang. Ia memeriksa jumlah CPU logis dan kapasitas RAM, tetapi tidak menyimpan identitas mesin, judul jendela atau nama place. Pengguna perlu menjaga kesamaan kondisi.

## Skenario 3 · Pantau Play, Stop dan klien baru

```powershell
npx.cmd . trace --seconds 180 --out playtest.html
```

Lakukan dua atau tiga siklus Play dan Stop. Buka HTML lokal, pilih metrik dan geser waktu. Saat jumlah proses berubah, gunakan laporan ini untuk membaca tiap sesi. `compare` khusus fase stabil. Contoh simulasi tersedia di [examples/preview.html](examples/preview.html) pada ZIP source.

| Metrik | Makna |
| --- | --- |
| Working set | RAM fisik suatu proses, termasuk halaman bersama. Penjumlahan bisa menghitung halaman yang sama berulang. |
| RAM privat | Bagian working set yang privat jika Windows menyediakan penghitung EX2. Nilai yang tak tersedia ditandai kosong. |
| Commit privat | Alokasi privat yang telah dijamin sistem. Sebagian dapat berada di luar RAM fisik. |
| CPU Studio | Waktu kernel dan pengguna proses selama interval, dinormalisasi terhadap jumlah CPU logis. |
| CPU seluruh PC | Aktivitas sistem termasuk browser, editor eksternal dan program lain. Metrik ini dikosongkan di atas 64 CPU logis. |
| Page fault pada bench | Jumlah per detik, mencakup soft fault dan hard fault. Tidak dapat langsung dibaca sebagai aktivitas disk. |

## Peluncuran dan ekspor

```powershell
npx.cmd . normal
npx.cmd . normal --new
npx.cmd . normal --place "D:\Proyek\MapBesar.rbxl" --dry-run
npx.cmd . glb --out "D:\Ekspor\Map.glb" "D:\Ekspor\Map.gltf"
```

Tanpa `--place` atau `--new`, peluncur menghindari pembukaan proses tambahan jika Studio terdeteksi. Penemuan otomatis mencari RobloxStudio.exe dan RobloxStudioBeta.exe di folder Roblox/Versions/version-* pada LocalAppData dan Program Files. Opsi `--studio` menerima path lengkap. Peluncur dan Boost memeriksa tanda tangan Roblox Corporation. Sensor baca saja mencocokkan nama file dan sesi, sehingga proses lain dengan nama sama dapat memengaruhi hasil.

GLB mengemas hasil ekspor glTF 2.0 dengan buffer .bin dan gambar PNG/JPEG lokal atau data URI. Kedua posisi `--out` didukung. Gambar dengan URI lokal identik berbagi payload tanpa mengubah piksel, nama atau sampler. Hanya gunakan ekspor tepercaya. Tidak ada unduhan resource, konversi OBJ atau pembacaan langsung .rbxl untuk ekspor. Gunakan alat impor dan ekspor Studio sesuai format tersedia. Batas JSON 128 MiB dan ukuran total GLB di bawah 4 GiB. Meshopt, WebP dan BasisU belum didukung. Laporan dan GLB menggunakan berkas baru.

## Migrasi dari 0.1.0

Jika profil lama masih aktif, klik **Pulihkan** pada toolbar lama sebelum menutup Studio. Bila Studio sudah crash, v0.1.0 tidak menyimpan nilai sebelumnya. Kembalikan nilai yang diketahui di pengaturan Studio. v0.2.1 tidak menebak atau menulis ulang kualitasnya. Setelah menyimpan pekerjaan dan menutup Studio, `npx.cmd . remove-toolbar` hanya melepas RobstuRust.rbxmx v0.1.0 yang ukuran dan hash-nya cocok. Plugin yang telah diubah dibiarkan.

Alias `map` dan `play` kini melakukan peluncuran normal. Mulai Play Test dari Studio. Opsi kualitas, pemasang toolbar dan mode tanpa plugin dihapus. Alias `focus` menjalankan Boost.

## Distribusi dan asal build

Repo 0.2.1 bersifat source-only. Biner lokal hasil kompilasi diabaikan oleh Git. Gunakan ZIP source tanpa riwayat untuk membuat repo publik bersih jika riwayat 0.1.0 masih memuat biner lama. Paket npm diberi `private: true` agar tidak dipublikasikan ke registry tanpa sengaja.

[Workflow rilis](.github/workflows/release.yml) dipicu oleh tag yang cocok dengan versi, misalnya `v0.2.1`. Workflow memanggil tes Windows, membangun ulang dari checkout bersih, membuat attestation untuk .exe, .tgz dan SHA256SUMS, memverifikasinya lalu membuat GitHub Release. Batasi hak push tag dan tinjau perubahan workflow sebelum rilis. Tidak ada akun atau remote GitHub yang ditanam di kode.

Contoh setelah pemilik repo menerbitkan rilis lewat workflow. Isi nama repo tepercaya sendiri di PowerShell. Jangan memakai contoh ini untuk build pratinjau lokal yang belum memiliki attestation.

```powershell
$repo = Read-Host 'Owner/RobstuRust'
$tag = 'v0.2.1'
$pkg = 'robsturust-0.2.1.tgz'
gh release download $tag --repo $repo --pattern $pkg --pattern 'robsturust.exe'
if ($LASTEXITCODE) { throw 'Unduhan gagal' }
foreach ($file in @($pkg,'robsturust.exe')) {
  gh attestation verify $file --repo $repo --signer-workflow "$repo/.github/workflows/release.yml" --source-ref "refs/tags/$tag" --deny-self-hosted-runners
  if ($LASTEXITCODE) { throw 'Asal build tidak terverifikasi' }
}
npx.cmd --yes ".\$pkg" doctor
```

`--verify` memeriksa kecocokan hash lokal dan format Windows x64. Jika biner dan hash diubah bersama, pemeriksaan ini tidak membuktikan asal. Gunakan GitHub CLI dari luar paket untuk memeriksa attestation sebelum menjalankan paket publik.

Baca [catatan riset](RESEARCH.md), [skenario QA](TESTING.md) dan [lisensi dependensi](THIRD_PARTY.md).
