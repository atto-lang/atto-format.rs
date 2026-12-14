#!/usr/bin/env node
// Actual Rust-produced Wasm scalar guests. No production actor/runtime proof.
// Dynamic signed division without a proof is deliberately checked as rejection.
import assert from 'node:assert/strict';
import {writeFileSync,readFileSync,mkdtempSync,rmSync} from 'node:fs';
import {tmpdir} from 'node:os';
import {join,resolve} from 'node:path';
import {execFileSync,spawnSync} from 'node:child_process';
const [formatterArg,compilerArg,...extra]=process.argv.slice(2);
assert.ok(formatterArg&&compilerArg&&extra.length===0,'usage: script FORMATTER ATTOC');
const formatter=resolve(formatterArg),compiler=resolve(compilerArg);
const work=mkdtempSync(join(tmpdir(),'atto-format-wasm-'));
const input=join(work,'guest.atto'),output=join(work,'guest.wasm');
const format=source=>{
  writeFileSync(input,source);
  return execFileSync(formatter,['--stdout',input],{encoding:'utf8',timeout:5000,maxBuffer:65536});
};
function compile(source){
  writeFileSync(input,source);rmSync(output,{force:true});
  const r=spawnSync(compiler,[input,'-o',output],{encoding:'utf8',timeout:30000,maxBuffer:65536});
  assert.ifError(r.error);assert.equal(r.signal,null,source);
  return r;
}
function execute(source){
  const r=compile(source);assert.equal(r.status,0,source+'\n'+r.stderr);
  const bytes=readFileSync(output);assert.ok(WebAssembly.validate(bytes));
  const mod=new WebAssembly.Module(bytes);
  const allowed=new Set(['print_i64','print_bool','print_str','print_newline','print_f64','actor_spawn','actor_send','state_register','state_enter','state_leave']);
  const deny=()=>{throw Error('unexpected host effect');};
  for(const imp of WebAssembly.Module.imports(mod))
    assert.ok(imp.module==='atto'&&imp.kind==='function'&&allowed.has(imp.name),'unexpected import');
  const inst=new WebAssembly.Instance(mod,{atto:Object.fromEntries([...allowed].map(k=>[k,deny]))});
  assert.equal(typeof inst.exports.main,'function');
  const p=inst.exports.panic_code;
  if(p)assert.equal(p.value,0);
  let result;
  try{result=inst.exports.main();}
  catch(e){
    if(!(e instanceof WebAssembly.RuntimeError)||!p)throw e;
    if(p.value===1)return 'OVERFLOW';
    if(p.value===2)return 'ZERO';
    throw e;
  }
  assert.equal(typeof result,'bigint');if(p)assert.equal(p.value,0);
  return 'VALUE:'+result;
}
const min=-(1n<<63n),max=(1n<<63n)-1n;
const vals=[min,-2n,-1n,0n,1n,2n,max];
const program=(expr,helper='')=>helper+'pub fnc main(): int {\n\treturn '+expr+';\n}\n';
const cases=[['2+3*4','VALUE:14'],['(2+3)*4','VALUE:20'],['(8-3)*5+2','VALUE:27'],
  ['100-(3+2)-19','VALUE:76'],['3*4-2*5-7','VALUE:-5'],
  [String(max)+'-1','VALUE:'+(max-1n)],[String(min),'VALUE:'+min],
  ['7 ^^ 3','VALUE:4'],['Integer.rem(7,3)+41','VALUE:42']].map(([e,w])=>[program(e),w]);
for(const op of ['+','-','*'])for(const a of vals)for(const b of vals){
  const v=op==='+'?a+b:op==='-'?a-b:a*b;
  cases.push([program('f('+a+','+b+')','fnc f(int a,int b): int {\n\treturn a'+op+'b;\n}\n'),
    v<min||v>max?'OVERFLOW':'VALUE:'+v]);
}
for(const a of vals)cases.push([program('f('+a+')','fnc f(int a): int {\n\treturn a/2;\n}\n'),'VALUE:'+a/2n]);
const rejected=[
  program('42/0'),program('-9223372036854775808/-1'),
  program('f(42,1)','fnc f(int a,int b): int {\n\treturn a/b;\n}\n'),
  program('f(-42)','fnc f(int a): int {\n\treturn a/-1;\n}\n')
];
let executions=0,rejections=0;
try{
  for(const [source,want] of cases){
    const formatted=format(source);assert.notEqual(formatted,source);assert.equal(format(formatted),formatted);
    for(const variant of [source,formatted]){assert.equal(execute(variant),want,variant);executions++;}
  }
  for(const source of rejected){
    const formatted=format(source);assert.notEqual(formatted,source);assert.equal(format(formatted),formatted);
    for(const variant of [source,formatted]){
      const r=compile(variant);assert.equal(r.status,1,variant+'\n'+r.stderr);
      assert.match(r.stderr,/E_UNSUPPORTED.*division/,variant+'\n'+r.stderr);
      assert.throws(()=>readFileSync(output),{code:'ENOENT'});rejections++;
    }
  }
  assert.equal(cases.length,163);assert.equal(executions,326);assert.equal(rejections,8);
  console.log(JSON.stringify({backend:'rust-to-wasm',sourceCases:cases.length,executions,rejectionCases:rejected.length,rejections,scope:'supported checked scalar subset; no actor guest proof'}));
}finally{rmSync(work,{recursive:true,force:true});}
