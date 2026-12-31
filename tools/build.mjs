import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { readFileSync, mkdirSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';

const base = fileURLToPath(new URL('../', import.meta.url));
const target = process.argv[2] || (process.platform === 'win32' ? 'x86_64-pc-windows-msvc' : 'x86_64-pc-windows-gnu');
if (!['x86_64-pc-windows-gnu','x86_64-pc-windows-msvc'].includes(target)) {
  throw new Error('Gunakan target Windows x64.');
}
const metadata = JSON.parse(execFileSync('cargo', ['metadata','--locked','--no-deps','--format-version','1'],{cwd:base,encoding:'utf8'}));
const pkg = JSON.parse(readFileSync(join(base,'package.json'),'utf8'));
if (metadata.packages[0].version !== pkg.version || metadata.packages[0].name !== pkg.name) {
  throw new Error('Nama atau versi Cargo dan npm berbeda.');
}
execFileSync('cargo',['build','--release','--locked','--target',target],{cwd:base,stdio:'inherit'});
const files = [pkg.name + '.exe', pkg.name + '-tray.exe'];
const out = join(base,'native');
mkdirSync(out,{recursive:true});
const sums = files.map((file) => {
  const data = readFileSync(join(metadata.target_directory,target,'release',file));
  writeFileSync(join(out,file),data);
  return createHash('sha256').update(data).digest('hex') + '  ' + file;
});
writeFileSync(join(out,'sha256.txt'),sums.join('\n')+'\n');
execFileSync(process.execPath,[join(base,'bin/cli.mjs'),'--verify'],{stdio:'inherit'});
