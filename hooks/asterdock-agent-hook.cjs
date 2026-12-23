#!/usr/bin/env node
// Read-only local hook. Adapted from Islet's hook event and build-status
// concepts (MIT, goprocker). Only returns an approval after explicit desktop opt-in and one-shot review. No online data.
"use strict";
const fs = require("node:fs");
const path = require("node:path");
const os = require("node:os");
const crypto = require("node:crypto");
const build = require("./build-status.cjs");
const LIMIT = 2 * 1024 * 1024;
const EVENTS = new Set(["SessionStart","UserPromptSubmit","PreToolUse","PostToolUse","PermissionRequest","Notification","Stop","SessionEnd"]);
function activityDir(env = process.env, home = os.homedir()) {
  return path.join(env.LOCALAPPDATA || path.join(home,"AppData","Local"),"AsterDock","agent-activity");
}
function clean(s, max) {
  return Array.from(String(s ?? "").replace(/[\u0000-\u001f\u007f]/g,"")).slice(0,max).join("");
}
function projectName(cwd) {
  return typeof cwd === "string" ? clean(cwd.replace(/\\/g,"/").replace(/\/+$/,"").split("/").pop(),70) : "";
}
function output(r) {
  if (typeof r === "string") return r.slice(-10000);
  if (!r || typeof r !== "object") return "";
  return [r.stdout,r.stderr,r.output].filter(v=>typeof v==="string").join("\n").slice(-10000);
}
function summarize(input, event, agent, at=Date.now()) {
  if (!EVENTS.has(event) || !["claude","codex"].includes(agent) || !input || typeof input !== "object" || Array.isArray(input)) return null;
  if (typeof input.session_id !== "string" || !input.session_id.trim() || input.session_id.length>1024) return null;
  const id=crypto.createHash("sha256").update(agent+"\0"+input.session_id).digest("hex");
  let state="working", activity="Working";
  const tool=typeof input.tool_name==="string" ? input.tool_name : "";
  const command=Array.isArray(input.tool_input?.command) ? input.tool_input.command.join(" ") : input.tool_input?.command;
  switch(event) {
    case "SessionStart": activity="Session started"; break;
    case "UserPromptSubmit": activity="Prompt submitted"; break;
    case "PermissionRequest": state="waiting"; activity="Permission requested"; break;
    case "Notification":
      state = /permission|waiting|input/i.test(String(input.message||"")) ? "waiting" : "done";
      activity = state==="waiting" ? "Needs attention" : "Notification received"; break;
    case "Stop": state="done"; activity="Response completed"; break;
    case "SessionEnd": state="ended"; activity="Session ended"; break;
    case "PreToolUse":
    case "PostToolUse": {
      const kind = /^(bash|shell|exec_command|local_shell|powershell)$/i.test(tool) ? build.kind(command) : "";
      if (kind) {
        if(event==="PreToolUse") activity=kind==="test"?"Running tests":"Building";
        else {
          const r=input.tool_response;
          const code=[r?.exit_code,r?.exitCode].find(x=>typeof x==="number");
          const explicitFailure=code!==undefined&&code!==0||r?.is_error===true||r?.isError===true;
          const result=build.result(output(r),explicitFailure);
          // Do not claim a pass merely because a transcript contained no obvious error.
          const verified=code===0||result.passed!==null||explicitFailure||!result.ok;
          activity=verified ? build.label(kind,result) : kind==="test"?"Tests finished":"Build finished";
        }
      } else {
        const labels={Read:"Reading files",Edit:"Editing files",Write:"Writing files",Grep:"Searching",Glob:"Finding files",Bash:"Terminal activity",PowerShell:"Terminal activity",exec_command:"Terminal activity",apply_patch:"Editing files",update_plan:"Updating plan"};
        activity=Object.hasOwn(labels,tool) ? labels[tool] : "Tool activity";
      }
      break;
    }
  }
  // The hook never persists prompts, raw commands, file paths, transcripts,
  // tool output, access tokens or the unhashed session ID.
  return {id,agent,project:projectName(input.cwd),state,activity,at};
}
function writeSnapshot(dir,snapshot) {
  if (!snapshot) return false;
  fs.mkdirSync(dir,{recursive:true,mode:0o700});
  const target=path.join(dir,snapshot.id+".json");
  const tmp=path.join(dir,"."+crypto.randomUUID()+".tmp");
  try {
    fs.writeFileSync(tmp,JSON.stringify(snapshot),{mode:0o600,flag:"wx"});
    fs.renameSync(tmp,target);
  } finally { try { fs.unlinkSync(tmp); } catch {} }
  // Only these generated snapshot files, no user documents or configuration.
  // Prune when the hook is used, not on an idle background timer.
  try {
    const files=fs.readdirSync(dir,{withFileTypes:true}).filter(e=>e.isFile()&&/^[0-9a-f]{64}\.json$/.test(e.name)).map(e=>({file:path.join(dir,e.name),at:fs.statSync(path.join(dir,e.name)).mtimeMs})).sort((a,b)=>b.at-a.at);
    for (const [i,f] of files.entries()) if (f.file!==target&&(i>=128||Date.now()-f.at>48*3600000)) try { fs.unlinkSync(f.file); } catch {}
  } catch {}
  return true;
}
function run() {
  const event=process.argv[2],agent=process.argv[3];
  let chunks=[],bytes=0;
  process.stdin.on("data",chunk=>{
    bytes+=chunk.length;
    if(bytes>LIMIT) { process.stdin.destroy(); process.exitCode=0; return; }
    chunks.push(chunk);
  });
  process.stdin.on("end",()=>{
    try {
      const input=JSON.parse(Buffer.concat(chunks).toString("utf8"));
      const snapshot=summarize(input,event,agent);
      writeSnapshot(activityDir(),snapshot);
      if(snapshot && event==="PermissionRequest") {
        const decision=require("./permission.cjs").review(input,agent,path.dirname(activityDir()));
        if(decision) process.stdout.write(JSON.stringify(decision));
      }
    } catch {}
  });
  process.stdin.on("error",()=>{});
}
if(require.main===module) run();
module.exports={activityDir,clean,projectName,summarize,writeSnapshot};
