#!/usr/bin/env node
// Executable scalar equivalence, not arbitrary source semantics or runtime parity.
import assert from 'node:assert/strict';
import {writeFileSync,mkdtempSync,rmSync} from 'node:fs';
import {tmpdir} from 'node:os';
import {join,resolve} from 'node:path';
import {pathToFileURL} from 'node:url';
import {execFileSync} from 'node:child_process';

const [formatterPath,compilerRoot,...extra]=process.argv.slice(2);
assert.ok(formatterPath&&compilerRoot&&extra.length===0,'usage: node script.mjs FORMATTER JS_COMPILER_ROOT');
const formatter=resolve(formatterPath);
const {compileAttoScalarV1}=await import(pathToFileURL(join(resolve(compilerRoot),'src/atto-scalar-v1.mjs')).href);
const dir=mkdtempSync(join(tmpdir(),'atto-format-guest-'));
const path=join(dir,'input.atto');
const format=s=>{
  writeFileSync(path,s);
  return execFileSync(formatter,['--stdout',path],{encoding:'utf8',input:'',timeout:5000,maxBuffer:65536});
};
let sourceCases=0,guestExecutions=0;
async function pair(original){
  const formatted=format(original);
  assert.notEqual(formatted,original,'fixture must exercise a formatting change');
  assert.equal(format(formatted),formatted,'formatter must be idempotent');
  const guests=[];
  for(const source of [original,formatted]){
    const esm=compileAttoScalarV1(source);
    guests.push(await import('data:text/javascript;charset=utf-8,'+encodeURIComponent(esm)));
  }
  sourceCases++;
  return guests;
}
const min=-(1n<<63n),max=(1n<<63n)-1n;
const values=[min,min+1n,-3037000500n,-2n,-1n,0n,1n,2n,3037000500n,max-1n,max];
function expected(op,a,b){
  if(op==='/'&&b===0n)return {error:'DIVISION_BY_ZERO'};
  const v=op==='+'?a+b:op==='-'?a-b:op==='*'?a*b:op==='/'?a/b:a^b;
  return v<min||v>max?{error:'OVERFLOW'}:{value:v};
}
try{
  for(const [expr,want] of [
    ['2+3*4',14n],['(2+3)*4',20n],['(8-3)*5+2',27n],
    ['100-(3+2)-19',76n],['3*4-2*5-7',-5n],
    ['9223372036854775807-1',max-1n],['-9223372036854775808',min],
    ['7 ^^ 3',4n],['Integer.rem(7,3)+41',42n]
  ]){
    const guests=await pair('pub fnc main(): int {\n\treturn '+expr+';\n}\n');
    for(const g of guests){assert.equal(g.main(),want,expr);guestExecutions++;}
  }
  for(const op of ['+','-','*','/','^^']){
    const guests=await pair('pub fnc f(int a,int b):int{\n\treturn a'+op+'b;\n}\n');
    for(const a of values)for(const b of values){
      const want=expected(op,a,b);
      for(const g of guests){
        if(want.error)assert.throws(()=>g.f(a,b),new RegExp(want.error));
        else assert.equal(g.f(a,b),want.value);
        guestExecutions++;
      }
    }
  }
  assert.equal(sourceCases,14);
  assert.equal(guestExecutions,1228);
  console.log(JSON.stringify({backend:'js-scalar-v1',sourceCases,guestExecutions,scope:'scalar checked arithmetic only'}));
}finally{rmSync(dir,{recursive:true,force:true});}
