"use strict";
// Read bounded recent local logs. No credential files, outbound calls or transcript output.
const fs=require("node:fs"),path=require("node:path"),os=require("node:os");
const MAX_BYTES=1024*1024,MAX_FILES=24,MAX_ENTRIES=6000;
function recent(root){
 const stack=[root],files=[];let count=0;
 while(stack.length&&count<MAX_ENTRIES){
  const dir=stack.pop();let entries;
  try{entries=fs.readdirSync(dir,{withFileTypes:true})}catch{continue}
  // Recent date directories first; bounded walk, no symlinks.
  entries.sort((a,b)=>a.name.localeCompare(b.name));
  for(const e of entries){if(++count>MAX_ENTRIES)break;
   const p=path.join(dir,e.name);if(e.isDirectory())stack.push(p);
   else if(e.isFile()&&e.name.endsWith(".jsonl"))try{files.push({p,mtime:fs.statSync(p).mtimeMs})}catch{}
  }
 }
 return files.sort((a,b)=>b.mtime-a.mtime).slice(0,MAX_FILES).map(x=>x.p);
}
function tail(p){
 let fd;try{
  fd=fs.openSync(p,"r");const n=fs.fstatSync(fd).size,len=Math.min(n,MAX_BYTES);
  const b=Buffer.alloc(len),read=fs.readSync(fd,b,0,len,n-len);
  let lines=b.subarray(0,read).toString("utf8").split("\n");if(n>len)lines.shift();
  return lines.flatMap(l=>{try{return [JSON.parse(l)]}catch{return []}});
 }catch{return []}finally{if(fd!==undefined)fs.closeSync(fd)}
}
const num=v=>Number.isFinite(v)&&v>=0?v:0;
function codex(entries){
 let best=null;
 for(const e of entries){
  const rl=e?.payload?.rate_limits||e?.payload?.info?.rate_limits||e?.rate_limits;
  const at=Date.parse(e?.timestamp);if(!rl||!Number.isFinite(at))continue;
  const windows=[rl.primary,rl.secondary].filter(w=>w&&Number.isFinite(w.used_percent)&&w.used_percent>=0)
   .map(w=>({usedPercent:Math.min(100,w.used_percent),windowMinutes:num(w.window_minutes)||null,resetAt:num(w.resets_at)?w.resets_at*1000:null}));
  if(windows.length&&(!best||at>best.at))best={at,windows,source:"local Codex rate_limits"};
 }return best;
}
function claude(entries){
 let best=null;const seen=new Set();let recentTokens=0;
 for(const e of entries){const u=e?.type==="assistant"&&e.message?.usage,at=Date.parse(e?.timestamp);
  if(!u||!Number.isFinite(at))continue;
  const inputTokens=num(u.input_tokens)+num(u.cache_read_input_tokens)+num(u.cache_creation_input_tokens);
  if(!best||at>best.at)best={at,inputTokens,outputTokens:num(u.output_tokens)};
  const id=e.message.id||e.uuid;if(typeof id==="string"&&!seen.has(id)&&Date.now()-at>=0&&Date.now()-at<=5*3600000){seen.add(id);recentTokens+=inputTokens+num(u.output_tokens)}
 }return best?{...best,recentTokens,planLimit:null,source:"bounded local Claude transcripts; not billing or plan quota"}:null;
}
function snapshot(env=process.env,home=os.homedir()){
 const c=recent(path.join(env.CODEX_HOME||path.join(home,".codex"),"sessions")).flatMap(tail);
 const a=recent(path.join(env.CLAUDE_CONFIG_DIR||path.join(home,".claude"),"projects")).flatMap(tail);
 return {at:Date.now(),codex:codex(c),claude:claude(a)};
}
if(require.main===module)process.stdout.write(JSON.stringify(snapshot()));
module.exports={recent,tail,codex,claude,snapshot};
