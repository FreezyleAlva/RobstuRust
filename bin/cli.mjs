#!/usr/bin/env node
import { spawnSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { fromRelease } from './release.mjs';
import { analysis, compare } from './analysis.mjs';
import { existsSync, readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';

const asset = (path) => new URL('../' + path, import.meta.url);
const text = (path) => readFileSync(asset(path), 'utf8');
const bundled = fileURLToPath(asset('native/robsturust.exe'));

function inspect(file, expected) {
  const payload = readFileSync(file);
  const actual = createHash('sha256').update(payload).digest('hex');
  if (expected !== null && expected !== actual) {
    throw new Error('Hash binary tidak cocok. Ambil ulang paket dari rilis tepercaya.');
  }
  const pe = payload.readUInt32LE(0x3c);
  if (payload.readUInt16LE(0) !== 0x5a4d || payload.readUInt32LE(pe) !== 0x4550 ||
      payload.readUInt16LE(pe + 4) !== 0x8664 || payload.readUInt16LE(pe + 24) !== 0x20b) {
    throw new Error('Target binary bukan Windows x64.');
  }
  return actual;
}

function verify(executable, attested) {
  if (attested) return inspect(executable, null);
  const files = ['robsturust.exe', 'robsturust-tray.exe'];
  if (![...files, 'sha256.txt'].every((file) => existsSync(asset('native/' + file)))) {
    throw new Error('Repo hanya berisi source. Bangun dahulu dengan npm run build di Windows atau gunakan paket Release yang telah diverifikasi.');
  }
  const sums = new Map(text('native/sha256.txt').trim().split(/\r?\n/).map((line) => line.split('  ').reverse()));
  // Both files are checked, because start copies them side by side.
  return files.map((file) => inspect(asset('native/' + file), sums.get(file) ?? ''))[0];
}

function main(args) {
  const first = args[0];
  if (['-h', '--help', 'help'].includes(first)) {
    process.stdout.write(text('src/help.txt') + `
Khusus npx
  analysis FOLDER    Buat workspace VS Code untuk Luau LSP. Setelan Studio diubah manual.
  compare A B        Bandingkan dua file JSON trace stabil dari PC yang sama.
  --verify           Cek SHA-256 lokal dan format binary. Asal rilis dicek terpisah.
  --release REPO     Gunakan GitHub CLI untuk unduh dan verifikasi rilis sebelum perintah.
                     Contoh npx.cmd . --release OWNER/RobstuRust start
`);
    return 0;
  }
  if (['-V', '--version', 'version'].includes(first)) {
    console.log(JSON.parse(text('package.json')).version);
    return 0;
  }
  if (first === 'analysis' || first === 'compare') {
    (first === 'analysis' ? analysis : compare)(args.slice(1));
    return 0;
  }
  const attested = first === '--release';
  const windows = process.platform === 'win32' && process.arch === 'x64';
  if (attested && !windows) throw new Error('Mode rilis memerlukan Windows x64.');
  const executable = attested ? fromRelease(args[1], JSON.parse(text('package.json')).version) : bundled;
  if (attested) args = args.slice(2);
  const hash = verify(executable, attested);
  if (args[0] === '--verify') {
    console.log('Windows x64 | SHA-256  ' + hash + (attested
      ? '  |  Attestation GitHub terverifikasi.'
      : '  |  Integritas lokal saja. Periksa asal dengan gh attestation verify.'));
    return 0;
  }
  if (!windows) throw new Error('Gunakan Windows 10/11 dengan Node.js x64 untuk menjalankan Studio.');
  const result = spawnSync(executable, args, { stdio: 'inherit', shell: false });
  if (result.error) throw result.error;
  return result.status ?? 1;
}

try {
  process.exitCode = main(process.argv.slice(2));
} catch (error) {
  console.error('RobstuRust | ' + error.message);
  process.exitCode = 1;
}
