import { closeSync, existsSync, fstatSync, openSync, readFileSync, statSync, writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';

// The profile is a separate workspace. Never edit Studio XML, an existing
// .vscode folder, the place, the user's other settings, or a Rojo sourcemap.
export function analysis(args) {
  if (args.length !== 1 || !args[0] || args[0].startsWith('-')) {
    throw new Error('Gunakan analysis FOLDER_PROYEK untuk folder skrip lokal atau proyek Rojo.');
  }
  const dir = resolve(args[0]);
  if (!statSync(dir).isDirectory()) throw new Error('Pilih folder proyek skrip, bukan berkas place.');
  const file = join(dir, 'RobstuRust.code-workspace');
  const hasMap = existsSync(join(dir, 'sourcemap.json'));
  const hasProject = existsSync(join(dir, 'default.project.json'));
  const profile = {
    folders: [{ path: '.' }],
    extensions: { recommendations: ['JohnnyMorganz.luau-lsp'] },
    settings: {
      'luau-lsp.platform.type': 'roblox',
      'luau-lsp.sourcemap.enabled': hasMap || hasProject,
      // Only consume an existing map. Never start a generator or overwrite it.
      'luau-lsp.sourcemap.autogenerate': false,
      'luau-lsp.sourcemap.sourcemapFile': 'sourcemap.json',
    },
  };
  writeFileSync(file, JSON.stringify(profile, null, 2) + '\n', { flag: 'wx' });
  console.log('Workspace baru  ' + file);
  console.log('1. Buka file workspace di VS Code. Instal ekstensi rekomendasi JohnnyMorganz.luau-lsp dan cek diagnostik Luau di panel Problems.');
  if (!hasMap && hasProject) console.log('2. Jika menggunakan Rojo, buat sourcemap.json dengan Rojo dari default.project.json. Pembuatan otomatis dinonaktifkan.');
  else if (!hasMap) console.log('2. Untuk proyek Studio tanpa Rojo, gunakan Script Sync pada skrip yang dipilih. Pemetaan DataModel belum tersedia.');
  else console.log('2. Luau LSP membaca sourcemap.json yang ada. Perbarui saat struktur berubah.');
  console.log('3. Rekam kondisi awal dengan trace. Catat setelan Enable Script Analysis. Bila perlu, matikan sendiri di Studio Settings setelah diagnostik luar berhasil.');
  console.log('4. Simpan pekerjaan, buka ulang Studio, rekam kondisi kedua dan jalankan compare. Aktifkan kembali nilai awal bila hasil memburuk.');
}

const nonnegative = (value) => Number.isFinite(value) && value >= 0;
const invalid = () => { throw new Error('Trace tidak lengkap, kondisi berubah atau format tidak sesuai. Gunakan dua JSON trace v0.2 dengan durasi sama dan fokus tetap.'); };
function readTrace(file) {
  if (!file.toLowerCase().endsWith('.json')) invalid();
  const fd = openSync(file, 'r');
  try {
    const info = fstatSync(fd);
    if (!info.isFile() || info.size > 32 * 1024 * 1024) invalid();
    return JSON.parse(readFileSync(fd, 'utf8'));
  } finally {
    closeSync(fd);
  }
}
export function summarize(trace) {
  const frames = trace?.frames;
  if (!Array.isArray(frames) || frames.length < 16 || frames.length > 3601 ||
      !Number.isSafeInteger(trace.logical_cpus) || trace.logical_cpus < 1 ||
      !nonnegative(trace.total_mib) || !trace.total_mib) invalid();
  let previous = 0, cpu = 0, system = 0, available = 0, commit = 0, resident = 0;
  let firstCommit, lastCommit, cohort, systemOK = true, residentOK = true, count;
  for (const [i, f] of frames.entries()) {
    if (!Array.isArray(f?.processes) || !f.processes.length || f.missed !== 0 ||
        !nonnegative(f.t) || !nonnegative(f.free) || f.free > trace.total_mib) invalid();
    const dt = f.t - previous;
    if (i ? dt < 0.25 || dt > 1.75 : f.t > 0.75) invalid();
    previous = f.t;
    const ids = new Set();
    const signature = [];
    let total = 0, focused = 0;
    for (const p of f.processes) {
      if (!Number.isSafeInteger(p?.id) || p.id < 1 || ids.has(p.id) ||
          typeof p.focused !== 'boolean' || !nonnegative(p.private) || !nonnegative(p.ram)) invalid();
      ids.add(p.id);
      signature.push([p.id, p.focused]);
      if (p.focused) focused++;
      if (i) {
        if (!nonnegative(p.cpu) || p.cpu > 105) invalid();
        cpu += p.cpu * dt;
      }
      total += p.private;
      if (p.resident == null) residentOK = false;
      else if (!nonnegative(p.resident) || p.resident > p.ram) invalid();
      else resident += p.resident;
    }
    if (focused !== 1) invalid();
    const sig = JSON.stringify(signature.sort((a, b) => a[0] - b[0]));
    cohort ??= sig;
    if (sig !== cohort) invalid();
    count = ids.size;
    firstCommit ??= total;
    lastCommit = total;
    commit += total;
    available += f.free;
    if (i) {
      if (f.system_cpu == null) systemOK = false;
      else if (!nonnegative(f.system_cpu) || f.system_cpu > 100) invalid();
      else system += f.system_cpu * dt;
    }
  }
  const duration = frames.at(-1).t - frames[0].t;
  return { count, duration, samples: frames.length, logical: trace.logical_cpus, capacity: trace.total_mib,
    studioCpu: cpu / duration, systemCpu: systemOK ? system / duration : null,
    privateRam: residentOK ? resident / frames.length : null,
    commit: commit / frames.length, growth: (lastCommit - firstCommit) * 60 / duration,
    available: available / frames.length };
}

export function compare(args) {
  if (args.length !== 2) throw new Error('Gunakan compare awal.json sesudah.json.');
  const [a, b] = args.map(path => summarize(readTrace(path)));
  if (['count','samples','logical','capacity'].some(k => a[k] !== b[k]) || Math.abs(a.duration-b.duration) > 1) invalid();
  console.log('Perbandingan ' + a.count + ' proses Studio. Angka terakhir adalah sesudah dikurangi awal.');
  for (const [k, label, unit] of [
    ['studioCpu', 'CPU Studio', 'poin %'], ['systemCpu', 'CPU seluruh PC', 'poin %'],
    ['privateRam', 'RAM privat Studio', 'MiB'], ['commit', 'Commit privat Studio', 'MiB'],
    ['growth', 'Pertumbuhan commit', 'MiB/menit'], ['available', 'RAM tersedia di PC', 'MiB'],
  ]) {
    if (a[k] == null || b[k] == null) console.log(label.padEnd(23) + 'tidak tersedia');
    else {
      const delta = b[k] - a[k];
      console.log(label.padEnd(23) + a[k].toFixed(2).padStart(10) + ' -> ' + b[k].toFixed(2).padStart(10)
        + '   ' + (delta > 0 ? '+' : '') + delta.toFixed(2) + ' ' + unit);
    }
  }
  console.log('RAM tersedia lebih tinggi berarti ruang lebih banyak. Bandingkan map, kamera, plugin dan aktivitas yang sama. Statistik PC mencakup aplikasi lain.');
}
