"use strict";
// Explicit opt-in, one-shot desktop review. No persisted tool input, no new permission rules.
const fs=require("node:fs"),path=require("node:path"),{spawnSync}=require("node:child_process");
const MAX=12000;
const REVIEWABLE=new Set(["Bash","PowerShell","apply_patch","Edit","Write","Read"]);
function payload(input,agent){
 if(!["claude","codex"].includes(agent)||input?.hook_event_name!=="PermissionRequest"||
 !REVIEWABLE.has(input.tool_name)||typeof input.cwd!=="string"||
 !input.tool_input||typeof input.tool_input!=="object"||Array.isArray(input.tool_input))return null;
 // Render non-ASCII and controls as explicit JSON escape sequences to prevent visual spoofing.
 const body=JSON.stringify({agent,tool:input.tool_name,cwd:input.cwd,input:input.tool_input},null,2)
 .replace(/[\u007f-\uffff]/g,c=>"\\u"+c.charCodeAt(0).toString(16).padStart(4,"0"));
 return body.length<=MAX?body:null;
}
function result(decision){
 if(!["allow","deny"].includes(decision))return null;
 return {hookSpecificOutput:{hookEventName:"PermissionRequest",decision:decision==="allow"?{behavior:"allow"}:{behavior:"deny",message:"Denied by the user in AsterDock."}}};
}
function enabled(dir){try{return fs.readFileSync(path.join(dir,"desktop-permissions.enabled"),"utf8").trim()==="explicit-opt-in-v1"}catch{return false}}
function review(input,agent,dir,run=spawnSync,platform=process.platform){
 if(platform!=="win32"||!enabled(dir))return null;
 const body=payload(input,agent);if(!body)return null;
 const script=path.resolve(__dirname,"../desktop/PermissionReview.ps1");
 const root=process.env.SystemRoot||"C:\\Windows";
 try{
  const job=run(path.join(root,"System32","WindowsPowerShell","v1.0","powershell.exe"),
   ["-NoLogo","-NoProfile","-NonInteractive","-STA","-File",script],
   {input:body,encoding:"utf8",windowsHide:true,timeout:26000,maxBuffer:1024,shell:false});
  if(job.error||job.status!==0||!enabled(dir))return null;
  return result(String(job.stdout||"").trim());
 }catch{return null}
}
module.exports={payload,result,enabled,review};
