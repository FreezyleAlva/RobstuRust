# RobstuRust 0.1.0 · Keputusan teknis

Catatan pemeriksaan 31 Desember 2026. Angka dari sumber eksternal tidak dipakai sebagai benchmark RobstuRust.

## Audit implementasi

### 1 · Analisis skrip

[error] Mode kualitas pada versi lama tidak menangani pertumbuhan memori saat type checker bekerja. Ada [laporan pertumbuhan RAM saat Script Analysis aktif](https://devforum.roblox.com/t/4743637) dan [kasus skrip dengan data berukuran besar](https://devforum.roblox.com/t/4962659). Itu bukti adanya kasus spesifik. Tidak ada pengukuran yang menetapkan sumber RAM terbesar di semua proyek.

[solution] Profil `analysis` membuat workspace baru untuk [Luau LSP](https://github.com/JohnnyMorganz/luau-lsp) dan mengarahkan pengguna ke [Script Sync](https://create.roblox.com/docs/scripting/sync) atau Rojo. [Referensi properti Studio](https://create.roblox.com/docs/reference/engine/classes/Studio) menandai Enable Script Analysis sebagai Roblox Script Security. Plugin biasa tidak memiliki akses tulis tersebut. Karena itu perubahan dilakukan sendiri melalui UI setelah analisis eksternal teruji. Salah satu pelapor baru melihat perbaikan setelah membuka ulang Studio dengan opsi sudah mati. Gunakan trace dan compare, termasuk metrik seluruh PC. Periksa [Memory](https://create.roblox.com/docs/studio/optimization/memory-usage) dan [Scene Analysis](https://create.roblox.com/docs/performance-optimization/scene-analysis) untuk membedakan Luau heap, tekstur, geometri serta animasi.

### 2 · Pemulihan kualitas lama

[error] Toolbar purwarupa hanya menyimpan nilai sebelum perubahan di memori. Setelah crash, nilai itu tidak bisa disimpulkan dari Level03.

[solution] Versi publik 0.1.0 menghapus penulisan kualitas, skrip RunScript, installer toolbar dan opsi tes tanpa plugin. Tidak ada lagi perubahan kualitas yang memerlukan pemulihan. [Plugin:SetSetting](https://create.roblox.com/docs/reference/engine/classes/Plugin#SetSetting) dapat menyimpan nilai yang memang dicatat saat plugin berjalan. Ia tidak dapat menemukan nilai yang hilang sebelum versi ini dibuat. Perintah migrasi membandingkan ukuran dan SHA-256 model asli sebelum penghapusan eksplisit. Tidak ada tindakan terhadap plugin lain.

### 3 · Provenance

[error] Hash yang dikirim bersama program hanya mendeteksi perbedaan dengan berkas pembandingnya. Pihak yang mengganti keduanya masih dapat menghasilkan pasangan yang cocok.

[solution] Source ZIP tidak membawa executable, folder native atau riwayat Git lama. Workflow release menerbitkan artefak terpisah setelah [attestation GitHub](https://docs.github.com/en/actions/how-tos/secure-your-work/use-artifact-attestations/use-artifact-attestations) dan pemeriksaan [gh attestation verify](https://cli.github.com/manual/gh_attestation_verify). Tag, identitas repo, workflow, jenis runner dan commit diperiksa dalam job. Attestation menghubungkan hasil build dengan workflow, tanpa menjamin kualitas program. Paket uji hasil kompilasi lokal belum mendapat attestation GitHub.

### 4 · Nama executable dan argumen

[error] Versi lama hanya mencari RobloxStudioBeta.exe. Contoh [Studio CLI](https://create.roblox.com/docs/studio/cli) memakai RobloxStudio.exe. Parser GLB juga mewajibkan posisi flag tertentu.

[solution] Kedua nama dicocokkan secara penuh, tanpa membedakan kapitalisasi, bagi penemuan instalasi dan proses. Jalur peluncuran serta pengaturan proses tetap memerlukan verifikasi penerbit dan path instalasi. Pemanggilan Studio hanya menggunakan argumen EditFile dan localPlaceFile bila diperlukan. Flag plugin lama dihapus. Input glTF dan pasangan opsi output dapat bertukar posisi. Opsi berulang tetap ditolak.

## Apa yang dikerjakan Windows

- [SetProcessInformation](https://learn.microsoft.com/en-us/windows/win32/api/processthreadsapi/nf-processthreadsapi-setprocessinformation) dan [GetProcessInformation](https://learn.microsoft.com/en-us/windows/win32/api/processthreadsapi/nf-processthreadsapi-getprocessinformation) dipakai untuk QoS dan prioritas memori. Perlakuan hemat energi dibatasi ke target minim yang dipantau. Proses dengan kebijakan nondefault dilewati per jenis kebijakan.
- [Scheduling Priorities](https://learn.microsoft.com/en-us/windows/win32/procthread/scheduling-priorities) menjelaskan pewarisan kelas prioritas rendah oleh proses anak dalam kondisi tertentu. Kelas prioritas CPU tidak diubah oleh versi ini.
- [Working set](https://learn.microsoft.com/en-us/windows/win32/memory/working-set) mencakup halaman bersama. [PROCESS_MEMORY_COUNTERS_EX2](https://learn.microsoft.com/en-us/windows/win32/api/psapi/ns-psapi-process_memory_counters_ex2) menyediakan working set privat pada sistem yang mendukungnya. Angka yang tidak tersedia tidak diganti dengan nol.
- [GetSystemTimes](https://learn.microsoft.com/en-us/windows/win32/api/processthreadsapi/nf-processthreadsapi-getsystemtimes) memasukkan waktu idle ke waktu kernel. Perhitungan di trace menguranginya dan menolak interval tak valid.
- [Mode pengujian Studio](https://create.roblox.com/docs/studio/testing-modes) memiliki beban klien dan server. [Pembaruan Studio Desember 2026](https://devforum.roblox.com/t/5035671) membahas pemuatan fitur bawaan saat dibutuhkan serta perilaku render saat agen bekerja. Catat versi dan status agen supaya perubahan Studio tidak keliru dihitung sebagai hasil alat ini.

## Contoh yang menggunakan Rust

| Proyek | Temuan yang dapat diperiksa |
| --- | --- |
| [obs-express-rs](https://github.com/clowd/obs-express-rs) | Perekam tanpa antarmuka grafis yang menggunakan libobs. Pemanggilnya ditulis ulang dalam Rust. |
| [RustBlender](https://github.com/bearcraft-studios/rustblender) | Repo menyebut tahap awal untuk membaca .blend dan menggambar mesh pada solid view. Kesetaraan semua fitur belum ditunjukkan. |
| [OpenCut](https://github.com/OpenCut-app/editor) | Editor tersendiri dengan rencana inti Rust lintas platform. Proyek ini tidak memodifikasi instalasi CapCut milik pengguna. |
| [Video Sculta di YouTube](https://www.youtube.com/watch?v=llmqJhgaLh0) | Deskripsi video membandingkan pekerjaan 3D pada lingkungan Colab. Angka uji tersebut tidak bisa diterapkan ke Studio atau perangkat pengguna. |

Pencarian langsung video TikTok diblokir oleh situs. Tidak ada angka dari TikTok yang dijadikan dasar keputusan. Contoh yang tersedia menunjukkan manfaat yang perlu diukur per pekerjaan yang benar-benar dipindahkan ke Rust. Dalam versi ini pekerjaan tersebut mencakup pengaturan proses Windows, pembacaan counter, pembuatan trace dan pengemasan GLB. Mesin render, fisika, type checker dan pengelola aset Roblox tetap berasal dari Studio.
