import validate from 'gltf-validator';
import assert from 'node:assert/strict';
import {execFileSync} from 'node:child_process';
import {readFileSync,writeFileSync,mkdtempSync,rmSync} from 'node:fs';
import {join} from 'node:path';
import {tmpdir} from 'node:os';

const cargo=JSON.parse(execFileSync('cargo',['metadata','--no-deps','--locked','--format-version','1'],{encoding:'utf8'}));
const bin=join(cargo.target_directory,'debug',process.platform==='win32'?'robsturust.exe':'robsturust');
const tmp=mkdtempSync(join(tmpdir(),'robsturust case '));
process.on('exit',()=>rmSync(tmp,{recursive:true,force:true}));
const input=join(tmp,'Studio export.gltf'), output=join(tmp,'Scene.glb');
const positions=new Float32Array([0,0,0,1,0,0,0,1,0]),uv=new Float32Array([0,0,1,0,0,1]);
writeFileSync(join(tmp,'Scene geometry.bin'),Buffer.concat([Buffer.from(positions.buffer),Buffer.from(uv.buffer)]));
writeFileSync(join(tmp,'paint.png'),Buffer.from('iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNk+A8AAQUBAScY42YAAAAASUVORK5CYII=','base64'));
const gltf={asset:{version:'2.0'},scene:0,scenes:[{nodes:[0]}],nodes:[{mesh:0}],buffers:[{uri:'Scene%20geometry.bin',byteLength:60}],bufferViews:[{buffer:0,byteLength:36,target:34962},{buffer:0,byteOffset:36,byteLength:24,target:34962}],accessors:[{bufferView:0,count:3,type:'VEC3',componentType:5126,min:[0,0,0],max:[1,1,0]},{bufferView:1,count:3,type:'VEC2',componentType:5126}],images:[{uri:'paint.png'},{uri:'paint.png'}],textures:[{source:0},{source:1}],materials:[{pbrMetallicRoughness:{baseColorTexture:{index:0}},emissiveTexture:{index:1},emissiveFactor:[1,1,1]}],meshes:[{primitives:[{attributes:{POSITION:0,TEXCOORD_0:1},material:0}]}]};
writeFileSync(input,JSON.stringify(gltf));
execFileSync(bin,['glb',input,'--out',output]);
const check=await validate.validateBytes(new Uint8Array(readFileSync(output)),{uri:'Scene.glb'});
console.log('glTF validator',check.issues);assert.equal(check.issues.numErrors,0);assert.equal(check.issues.numWarnings,0);
for (const action of ['normal','map','play']) {
 const actual=execFileSync(bin,[action,'--dry-run'],{encoding:'utf8'});
 assert.equal(actual.trim(),'RobloxStudioBeta.exe  []');
}
console.log('Studio launches without rendering flags, scripts, or plugin switches.');
