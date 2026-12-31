import assert from 'node:assert/strict';
import { test } from 'node:test';
import { spawnSync } from 'node:child_process';
import { cpSync, mkdtempSync, writeFileSync, appendFileSync, rmSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { tmpdir } from 'node:os';
import { fileURLToPath } from 'node:url';
const root = fileURLToPath(new URL('..',import.meta.url));
const invoke = (args,dir=root) => spawnSync(process.execPath, [join(dir,'bin','cli.mjs'), ...args],{cwd:tmpdir(),encoding:'utf8',shell:false});
test('help and version are independent of current directory',()=>{
  const pkg=JSON.parse(readFileSync(join(root,'package.json')));
  assert.equal(invoke(['--version']).stdout.trim(),pkg.version);
  const help=invoke(['--help']).stdout;
  assert.match(help,/bench/);
  assert.match(help,/add-on eksternal/i);
  assert.match(pkg.description,/external add-on/i);
  const readme=readFileSync(join(root,'README.md'),'utf8');
  assert.match(readme.split('\n')[2],/external add-on/i);
  assert.ok(readme.includes('robsturust-'+pkg.version+'.tgz'));
  assert.ok(readme.includes('RobstuRust-'+pkg.version+'.zip'));
  assert.match(invoke(['--help']).stdout,new RegExp(pkg.version.replaceAll('.','\\.')));
  const asset='RobstuRust-windows-x64.zip';
  const read=(path)=>readFileSync(join(root,path),'utf8');
  assert.ok(read('CHANGELOG.md').includes('\n## '+pkg.version+'\n'));
  for (const path of ['README.md','install.ps1','.github/workflows/release.yml']) assert.ok(read(path).includes(asset),path);
  for (const item of ['preinstall','postinstall','prepare','install']) assert.equal(pkg.scripts[item],undefined);
});
test('integrity and machine type of release',()=>{
  const r=invoke(['--verify']);
  assert.equal(r.status,0,r.stderr);
  assert.match(r.stdout,/Windows x64.+[a-f0-9]{64}/);
});
test('altered copy fails without running',()=>{
  for (const name of ['robsturust.exe','robsturust-tray.exe']) {
    const dir=mkdtempSync(join(tmpdir(),'robsturust space '));
    try{
      for (const part of ['native','bin']) cpSync(join(root,part),join(dir,part),{recursive:true});
      appendFileSync(join(dir,'native',name),'!');
      const result=invoke(['--verify'],dir);
      assert.equal(result.status,1);
      assert.match(result.stderr,/Hash binary/);
    }finally{rmSync(dir,{recursive:true,force:true});}
  }
});
test('launcher respects platform and rejects obsolete switches',()=>{
  const r=invoke(['normal','--dry-run']);
  if (process.platform==='win32' && process.arch==='x64'){
    assert.equal(r.status,0,r.stderr);
    assert.equal(r.stdout.trim(),'RobloxStudioBeta.exe  []');
    for(const command of ['no-plugins','bench-plugins','toolbar','--quality']){
      assert.notEqual(invoke([command,'--dry-run']).status,0);
    }
  }else{
    assert.equal(r.status,1);
    assert.match(r.stderr,/Windows/);
  }
});
test('workspace only recommends Luau LSP, preserves settings and never runs a generator',()=>{
  const dir=mkdtempSync(join(tmpdir(),'robsturust lsp '));
  try{
    writeFileSync(join(dir,'sourcemap.json'),'unchanged');
    const result=invoke(['analysis',dir]);
    assert.equal(result.status,0,result.stderr);
    const file=join(dir,'RobstuRust.code-workspace');
    const settings=JSON.parse(readFileSync(file));
    assert.deepEqual(settings.folders,[{path:'.'}]);
    assert.equal(settings.settings['luau-lsp.sourcemap.autogenerate'],false);
    assert.equal(settings.settings['luau-lsp.sourcemap.enabled'],true);
    assert.deepEqual(settings.extensions.recommendations,['JohnnyMorganz.luau-lsp']);
    assert.equal(readFileSync(join(dir,'sourcemap.json'),'utf8'),'unchanged');
    assert.notEqual(invoke(['analysis',dir]).status,0);
    assert.deepEqual(JSON.parse(readFileSync(file)),settings);
  }finally{rmSync(dir,{recursive:true,force:true});}
});
function makeTrace(external=false) {
  return {logical_cpus:8,total_mib:8192,
    frames:Array.from({length:31},(_,i)=>({t:i,free:external?1000:1200,missed:0,system_cpu:i?(external?30:23):null,
      processes:[{id:1,cpu:i?(external?5:10):null,focused:true,ram:700,resident:external?300:500,private:1000+i}]}))};
}
test('compare preserves a whole-machine regression even if Studio alone looks better',()=>{
  const dir=mkdtempSync(join(tmpdir(),'robsturust trace '));
  try{
    const a=join(dir,'a.json'),b=join(dir,'b.json');
    writeFileSync(a,JSON.stringify(makeTrace()));
    writeFileSync(b,JSON.stringify(makeTrace(true)));
    const result=invoke(['compare',a,b]);
    assert.equal(result.status,0,result.stderr);
    assert.match(result.stdout,/CPU Studio[^\n]+-5\.00/);
    assert.match(result.stdout,/CPU seluruh PC[^\n]+\+7\.00/);
    assert.match(result.stdout,/RAM tersedia[^\n]+-200\.00/);
    assert.match(result.stdout,/Pertumbuhan commit\s+60\.00/);
    for(const change of [
      f=>f.missed++,f=>f.processes[0].focused=false,f=>f.processes[0].id=2,
      f=>f.processes[0].cpu=null,f=>f.t=-1,f=>f.processes.push(f.processes[0]),
    ]){
      const broken=makeTrace();
      change(broken.frames[18]);
      writeFileSync(b,JSON.stringify(broken));
      assert.notEqual(invoke(['compare',a,b]).status,0);
    }
  }finally{rmSync(dir,{recursive:true,force:true});}
});
test('the source checkout can prepare a profile without a bundled binary',()=>{
  const dir=mkdtempSync(join(tmpdir(),'robsturust source '));
  try{
    cpSync(join(root,'bin'),join(dir,'bin'),{recursive:true});
    assert.match(invoke(['--verify'],dir).stderr,/npm run build/);
    assert.equal(invoke(['analysis',dir],dir).status,0);
    const file=JSON.parse(readFileSync(join(dir,'RobstuRust.code-workspace')));
    assert.equal(file.settings['luau-lsp.sourcemap.enabled'],false);
  }finally{rmSync(dir,{recursive:true,force:true});}
});

import { obtain } from '../bin/release.mjs';
import { existsSync } from 'node:fs';
test('release adapter checks repository, tag, signer and provenance on every use',()=>{
  const temp=mkdtempSync(join(tmpdir(),'robsturust releases '));
  const calls=[];
  function mock(args) {
    calls.push(args);
    if(args[0]==='release') writeFileSync(join(args.at(-1),'robsturust.exe'),Buffer.alloc(512));
  }
  try{
    const repo='owner/RobstuRust';
    const path=obtain(repo,'0.2.0',temp,mock);
    assert.ok(existsSync(path));
    assert.equal(obtain(repo,'0.2.0',temp,mock),path);
    assert.deepEqual(calls.map(x=>x[0]),['release','attestation','attestation']);
    for(const call of calls.slice(1)){
      assert.equal(call[1],'verify');
      assert.equal(call[call.indexOf('--repo')+1],repo);
      assert.equal(call[call.indexOf('--source-ref')+1],'refs/tags/v0.2.0');
      assert.equal(call[call.indexOf('--signer-workflow')+1],repo+'/.github/workflows/release.yml');
      assert.ok(call.includes('--deny-self-hosted-runners'));
    }
    assert.throws(()=>obtain(repo,'0.2.0',temp,()=>{throw Error('revoked');}),/revoked/);
  }finally{rmSync(temp,{recursive:true,force:true});}
});
test('bad coordinates, failed authentication and invalid assets fail closed',()=>{
  const temp=mkdtempSync(join(tmpdir(),'robsturust rejected '));
  try{
    for(const input of ['../RobstuRust','--help','owner/x;echo','https://example.invalid','owner/one/repo']){
      assert.throws(()=>obtain(input,'0.2.0',temp,()=>assert.fail()),/repo tepercaya/);
    }
    const blocked=(args)=>{
      if(args[0]==='release') writeFileSync(join(args.at(-1),'robsturust.exe'),Buffer.alloc(1000));
      else throw Error('denied');
    };
    assert.throws(()=>obtain('owner/RobstuRust','0.2.0',temp,blocked),/denied/);
    let downloaded=false;
    assert.throws(()=>obtain('owner/RobstuRust','0.2.0',temp,args=>{
      downloaded=args[0]==='release';
      writeFileSync(join(args.at(-1),'robsturust.exe'),'x');
    }),/tidak sesuai/);
    assert.ok(downloaded);
  }finally{rmSync(temp,{recursive:true,force:true});}
});
