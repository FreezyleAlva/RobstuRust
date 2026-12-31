// Explicit mode only. The operator chooses the trusted GitHub owner and
// repository. Never infer trust from an arbitrary Git remote or from the asset.
import { spawnSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { existsSync, lstatSync, mkdirSync, mkdtempSync, linkSync, rmSync } from 'node:fs';
import { isAbsolute, join } from 'node:path';

export function obtain(repo, version, root, gh) {
  if (typeof repo !== 'string' || !/^[A-Za-z0-9][A-Za-z0-9-]{0,38}\/[A-Za-z0-9_][A-Za-z0-9_.-]{0,99}$/.test(repo)
      || !/^\d+\.\d+\.\d+$/.test(version)) {
    throw new Error('Pilih repo tepercaya dengan --release OWNER/RobstuRust dan versi rilis stabil.');
  }
  if (!root || !isAbsolute(root)) throw new Error('LocalAppData tidak tersedia.');
  const tag = 'v' + version;
  const key = createHash('sha256').update(repo.toLowerCase()).digest('hex');
  const dir = join(root, 'RobstuRust', 'releases', key, tag);
  mkdirSync(dir, {recursive: true});
  const check = (file) => {
    const metadata = lstatSync(file);
    if (!metadata.isFile() || metadata.size < 256 || metadata.size > 64 * 1024 * 1024)
      throw new Error('Berkas rilis tidak sesuai.');
    gh(['attestation', 'verify', file, '--repo', repo, '--signer-workflow',
        repo + '/.github/workflows/release.yml', '--source-ref', 'refs/tags/' + tag,
        '--deny-self-hosted-runners']);
  };
  const file = join(dir, 'robsturust.exe');
  if (existsSync(file)) {
    check(file); // A cache hit must pass verification again.
    return file;
  }
  const temp = mkdtempSync(join(dir, 'download-'));
  try {
    const candidate = join(temp, 'robsturust.exe');
    gh(['release', 'download', tag, '--repo', repo, '--pattern', 'robsturust.exe', '--dir', temp]);
    check(candidate);
    // Publish on the same volume without replacing any pre-existing file.
    linkSync(candidate, file);
    return file;
  } finally {
    rmSync(temp, { recursive: true, force: true });
  }
}

export function fromRelease(repo, version) {
  const base = process.env.ProgramFiles;
  const gh = base && isAbsolute(base) && join(base, 'GitHub CLI', 'gh.exe');
  if (!gh || !existsSync(gh)) {
    throw new Error('Diperlukan GitHub CLI di Program Files\\GitHub CLI. Alternatifnya bangun dari source dengan npm run build.');
  }
  return obtain(repo, version, process.env.LOCALAPPDATA, (args) => {
    const result = spawnSync(gh, args, { stdio: 'inherit', shell: false,
      env: { ...process.env, GH_HOST: 'github.com', GH_PROMPT_DISABLED: '1', GH_NO_UPDATE_NOTIFIER: '1' } });
    if (result.error || result.status !== 0)
      throw new Error('Unduhan atau verifikasi GitHub gagal. Binary tidak dijalankan.');
  });
}
