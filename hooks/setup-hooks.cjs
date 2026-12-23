#!/usr/bin/env node
// Explicit install/removal only; preserves unrelated hook handlers and backs up
// the exact previous settings bytes. Inspired by Islet's hook installation.
"use strict";
const fs=require("node:fs"), path=require("node:path"), os=require("node:os"), crypto=require("node:crypto");
const {activityDir}=require("./asterdock-agent-hook.cjs");
const MARK="asterdock-agent-hook.cjs";
const events={
  claude:["SessionStart","UserPromptSubmit","PreToolUse","PostToolUse","PermissionRequest","Notification","Stop","SessionEnd"],
  codex:["SessionStart","UserPromptSubmit","PermissionRequest","PostToolUse","Stop","SessionEnd"]
};
function targets(env=process.env, home=os.homedir()) {
  return {claude:path.join(env.CLAUDE_CONFIG_DIR||path.join(home,".claude"),"settings.json"),codex:path.join(env.CODEX_HOME||path.join(home,".codex"),"hooks.json")};
}
function readConfig(file) {
  let raw;
  try { raw=fs.readFileSync(file); } catch(e) { if (e.code==="ENOENT") return {raw:null,value:{}}; throw e; }
  const value=JSON.parse(raw.toString("utf8").replace(/^\uFEFF/,""));
  if(!value||typeof value!=="object"||Array.isArray(value)) throw Error("Settings must be a JSON object: "+file);
  if(value.hooks!==undefined&&(!value.hooks||typeof value.hooks!=="object"||Array.isArray(value.hooks)||!Object.values(value.hooks).every(Array.isArray))) throw Error("Existing hook configuration has an unsupported shape: "+file);
  return {raw,value};
}
function quote(s) {
  // Deliberately reject shell expansion characters, rather than guessing at
  // escaping rules across cmd.exe, PowerShell and POSIX shells.
  if(/["\r\n%!$`]/.test(s)) throw Error("Move AsterDock to a folder without shell expansion characters.");
  return '"'+s.replace(/\\/g,"/")+'"';
}
function ours(h) {
  return h?.type==="command"&&typeof h.command==="string"&&h.command.includes(MARK)&&/\b(?:claude|codex)$/.test(h.command);
}
function without(groups) {
  return groups.flatMap(g=>{
    if(!g||!Array.isArray(g.hooks))return [g];
    const next=g.hooks.filter(h=>!ours(h));
    if(next.length===g.hooks.length) return [g];
    return next.length ? [{...g,hooks:next}] : [];
  });
}
function modified(value,agent,install,script) {
  const v=structuredClone(value);
  if(!install&&!v.hooks) return v;
  v.hooks||={};
  for(const name of Object.keys(v.hooks)) {
    const next=without(v.hooks[name]);
    if(next.length) v.hooks[name]=next; else delete v.hooks[name];
  }
  if(install) for(const ev of events[agent]) {
    const cmd="node "+quote(script)+" "+ev+" "+agent;
    const group={...(ev==="PreToolUse"?{matcher:"Bash|PowerShell"}:ev==="PostToolUse"?{matcher:"*"}:{}),hooks:[{type:"command",command:cmd,timeout:ev==="PermissionRequest"?30:5}]};
    (v.hooks[ev]||=[]).push(group);
  }
  if(!Object.keys(v.hooks).length) delete v.hooks;
  return v;
}
function atomic(file,obj,raw) {
  const dest=raw ? fs.realpathSync(file):file;
  fs.mkdirSync(path.dirname(dest),{recursive:true});
  if(raw) {
    const backup=dest+".asterdock-backup-"+Date.now()+"-"+crypto.randomBytes(3).toString("hex");
    fs.writeFileSync(backup,raw,{flag:"wx",mode:0o600});
  }
  const tmp=dest+".asterdock-"+crypto.randomUUID()+".tmp";
  try {
    fs.writeFileSync(tmp,JSON.stringify(obj,null,2)+"\n",{flag:"wx",mode:0o600});
    if(raw) { try {fs.chmodSync(tmp,fs.statSync(dest).mode&0o777);}catch{} }
    fs.renameSync(tmp,dest);
  } finally {try {fs.unlinkSync(tmp);}catch{}}
}
function change(action,selection,files=targets(),script=path.join(__dirname,MARK)) {
  if(!["install","remove"].includes(action)||!["claude","codex","both"].includes(selection)) throw Error("Use install|remove claude|codex|both.");
  const agents=selection==="both"?["claude","codex"]:[selection];
  // Validate every selected config before changing even one.
  const plans=agents.map(agent=>{
    const file=files[agent],{raw,value}=readConfig(file);
    return {agent,file,raw,value,next:modified(value,agent,action==="install",script)};
  });
  for(const p of plans) {
    if(JSON.stringify(p.next)===JSON.stringify(p.value)) continue;
    atomic(p.file,p.next,p.raw);
  }
  return plans.map(p=>p.agent);
}
function clearActivity(agents,dir=activityDir()) {
  try {
    for(const e of fs.readdirSync(dir,{withFileTypes:true})) {
      if(!e.isFile()||!/^[0-9a-f]{64}\.json$/.test(e.name))continue;
      try {
        const file=path.join(dir,e.name);
        const s=JSON.parse(fs.readFileSync(file,"utf8"));
        if(agents.includes(s.agent)) fs.unlinkSync(file);
      } catch {}
    }
  } catch {}
}
if(require.main===module) {
  try {
    const [action,selection]=process.argv.slice(2);
    const agents=change(action,selection);
    if(action==="remove")clearActivity(agents);
    console.log("AsterDock "+action+" completed for "+agents.join(", ")+". Restart coding sessions to reload hooks.");
  } catch(e) { console.error("Hook setup did not complete: "+e.message); process.exitCode=1; }
}
module.exports={targets,readConfig,quote,ours,without,modified,change,clearActivity};
