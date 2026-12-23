"use strict";
const {test}=require("node:test"),assert=require("node:assert/strict"),fs=require("node:fs"),os=require("node:os"),path=require("node:path");
const perm=require("../hooks/permission.cjs"),usage=require("../hooks/usage-snapshot.cjs");
const req={hook_event_name:"PermissionRequest",tool_name:"Bash",cwd:"C:\\Work",tool_input:{command:"echo hi",description:"test"}};
function temp(t){const d=fs.mkdtempSync(path.join(os.tmpdir(),"asterdock-desktop-"));t.after(()=>fs.rmSync(d,{recursive:true,force:true}));return d}
test("permission payload includes exact command and cwd, disallows unsupported and oversized requests",()=>{
 const body=perm.payload(req,"codex");assert.deepEqual(JSON.parse(body),{agent:"codex",tool:"Bash",cwd:req.cwd,input:req.tool_input});
 assert.equal(perm.payload({...req,tool_name:"mcp__unknown"},"codex"),null);
 assert.equal(perm.payload({...req,tool_input:{command:"a".repeat(15000)}},"claude"),null);
 assert.match(perm.payload({...req,tool_input:{command:"x\u202ey"}},"claude"),/\\u202e/);
});
test("no desktop review without explicit marker",t=>{const d=temp(t);let called=false;assert.equal(perm.review(req,"codex",d,()=>{called=true},"win32"),null);assert.equal(called,false)});
test("only exact explicit allow or deny is returned; timeout, missing UI or other output never approves",t=>{
 const d=temp(t);fs.writeFileSync(path.join(d,"desktop-permissions.enabled"),"explicit-opt-in-v1");
 for(const response of [{status:0,stdout:""},{status:0,stdout:"allow\nextra"},{status:1,stdout:"allow"},{status:0,stdout:"allow",error:Error("timeout")}])assert.equal(perm.review(req,"claude",d,()=>response,"win32"),null);
 const allowed=perm.review(req,"claude",d,(exe,args,options)=>{assert.equal(options.shell,false);assert.equal(JSON.parse(options.input).input.command,"echo hi");return {status:0,stdout:"allow"}},"win32");
 assert.deepEqual(allowed,{hookSpecificOutput:{hookEventName:"PermissionRequest",decision:{behavior:"allow"}}});
 assert.equal(perm.review(req,"codex",d,()=>({status:0,stdout:"deny"}),"win32").hookSpecificOutput.decision.behavior,"deny");
 assert.equal(perm.review(req,"codex",d,()=>{fs.unlinkSync(path.join(d,"desktop-permissions.enabled"));return {status:0,stdout:"allow"}},"win32"),null);
});
test("Codex usage uses latest timestamp and real provider windows only",()=>{
 const entry=(timestamp,pct)=>({timestamp,payload:{rate_limits:{primary:{used_percent:pct,window_minutes:300,resets_at:200}}}});
 const latest=usage.codex([entry("2026-12-20T10:00:00Z",34),entry("2026-12-19T10:00:00Z",90)]);
 assert.equal(latest.windows[0].usedPercent,34);assert.equal(latest.windows[0].windowMinutes,300);assert.equal(latest.windows[0].resetAt,200000);assert.equal(usage.codex([{}]),null);
});
test("Claude context count does not invent a plan quota and deduplicates messages",()=>{
 const e={type:"assistant",timestamp:new Date().toISOString(),message:{id:"m1",usage:{input_tokens:10,output_tokens:7,cache_read_input_tokens:5,cache_creation_input_tokens:2}}};
 const latest=usage.claude([e,e]);assert.equal(latest.inputTokens,17);assert.equal(latest.recentTokens,24);assert.equal(latest.planLimit,null);
});
test("usage walks local logs and emits only numeric metrics, not content",t=>{
 const d=temp(t),p=path.join(d,"projects");fs.mkdirSync(p);
 fs.writeFileSync(path.join(p,"a.jsonl"),JSON.stringify({type:"assistant",timestamp:new Date().toISOString(),message:{id:"m1",content:"PRIVATE TEXT",usage:{input_tokens:123}}})+"\n{invalid");
 const s=usage.snapshot({CLAUDE_CONFIG_DIR:d,CODEX_HOME:d},d);assert.equal(s.claude.inputTokens,123);assert.doesNotMatch(JSON.stringify(s),/PRIVATE TEXT|m1/);
});
