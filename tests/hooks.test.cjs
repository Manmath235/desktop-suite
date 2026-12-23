"use strict";
const {test}=require("node:test");
const assert=require("node:assert/strict");
const fs=require("node:fs"), path=require("node:path"), os=require("node:os"), {spawnSync}=require("node:child_process");
const {summarize,writeSnapshot,projectName,activityDir}=require("../hooks/asterdock-agent-hook.cjs");
const {modified,change,readConfig,clearActivity}=require("../hooks/setup-hooks.cjs");
const build=require("../hooks/build-status.cjs");
function temp(t) {const d=fs.mkdtempSync(path.join(os.tmpdir(),"asterdock-test-"));t.after(()=>fs.rmSync(d,{recursive:true,force:true}));return d;}
const input={session_id:"session-123",cwd:"C:\\Work\\Client portal",prompt:"SECRET PROMPT",transcript_path:"C:\\secret",tool_input:{command:"npm test",password:"secret"}};
test("Claude and Codex sessions are separated and only a project basename persists",()=>{
 const a=summarize(input,"UserPromptSubmit","claude",100),b=summarize(input,"UserPromptSubmit","codex",100);
 assert.equal(a.project,"Client portal");assert.notEqual(a.id,b.id);assert.equal(a.id.length,64);
 assert.deepEqual(Object.keys(a),["id","agent","project","state","activity","at"]);
 assert.doesNotMatch(JSON.stringify(a),/SECRET|secret|npm test|session-123|C:\\/);
});
test("invalid, unknown and empty events are dropped",()=>{
 for(const v of [null,[],{}, {session_id:""}, {session_id:8}])assert.equal(summarize(v,"Stop","claude"),null);
 assert.equal(summarize(input,"Unknown","claude"),null);
 assert.equal(summarize(input,"Stop","alien"),null);
});
test("permission event is read-only; lifecycle becomes done or ended",()=>{
 assert.equal(summarize(input,"PermissionRequest","claude").state,"waiting");
 assert.equal(summarize(input,"Stop","claude").state,"done");
 assert.equal(summarize(input,"SessionEnd","claude").state,"ended");
});
test("build classifier and summaries distinguish failure and unknown results",()=>{
 const i={...input,tool_name:"Bash"};
 assert.equal(summarize(i,"PreToolUse","claude").activity,"Running tests");
 assert.equal(summarize({...i,tool_response:{exit_code:1,stderr:"test failed"}},"PostToolUse","claude").activity,"Tests failed");
 assert.equal(summarize({...i,tool_response:{exit_code:0,stdout:"# pass 6\n# fail 0"}},"PostToolUse","claude").activity,"6 passed");
 assert.equal(summarize(i,"PostToolUse","claude").activity,"Tests finished");
 assert.equal(build.kind("cargo build --release"),"build");
});
test("project labels strip control characters and are bounded",()=>{
 assert.equal(projectName("/a/b/"),"b");
 assert.equal(projectName("C:\\things\\new\nproject"),"newproject");
 assert.equal(projectName("/"+ "a".repeat(300)).length,70);
});
test("atomic snapshots replace the previous state and leave no temp file",t=>{
 const d=temp(t),a=summarize(input,"UserPromptSubmit","claude",100),b=summarize(input,"Stop","claude",101);
 writeSnapshot(d,a);writeSnapshot(d,b);
 assert.deepEqual(fs.readdirSync(d),[a.id+".json"]);
 assert.deepEqual(JSON.parse(fs.readFileSync(path.join(d,a.id+".json"),"utf8")),b);
});
test("hook executable handles real stdin without outputting permissions",t=>{
 const d=temp(t),job=spawnSync(process.execPath,[path.resolve(__dirname,"../hooks/asterdock-agent-hook.cjs"),"PermissionRequest","codex"],{input:JSON.stringify(input),encoding:"utf8",env:{...process.env,LOCALAPPDATA:d}});
 assert.equal(job.status,0);assert.equal(job.stdout,"");assert.equal(job.stderr,"");
 const dir=activityDir({LOCALAPPDATA:d});
 const [file]=fs.readdirSync(dir);
 assert.equal(JSON.parse(fs.readFileSync(path.join(dir,file),"utf8")).state,"waiting");
});
test("malformed hook stdin makes no file and returns zero",t=>{
 const d=temp(t),job=spawnSync(process.execPath,[path.resolve(__dirname,"../hooks/asterdock-agent-hook.cjs"),"Stop","claude"],{input:"{invalid",encoding:"utf8",env:{...process.env,LOCALAPPDATA:d}});
 assert.equal(job.status,0);assert.equal(job.stdout,"");assert.equal(fs.existsSync(activityDir({LOCALAPPDATA:d})),false);
});
test("install is idempotent and preserves other settings/hooks",()=>{
 const original={custom:true,hooks:{PostToolUse:[{matcher:"Read",hooks:[{type:"command",command:"other hook"}]}]}};
 const script="/tmp/asterdock-agent-hook.cjs";
 const a=modified(original,"claude",true,script,"/node"),b=modified(a,"claude",true,script,"/node");
 assert.deepEqual(a,b);assert.equal(a.hooks.PostToolUse.length,2);assert.deepEqual(a.hooks.PostToolUse[0],original.hooks.PostToolUse[0]);
 assert.deepEqual(modified(a,"claude",false,script,"/node"),original);
});
test("both configs are checked before any writes",t=>{
 const d=temp(t),files={claude:path.join(d,"claude.json"),codex:path.join(d,"codex.json")};
 fs.writeFileSync(files.claude,'{"custom":true}');fs.writeFileSync(files.codex,'{"hooks":42}');
 assert.throws(()=>change("install","both",files,"/tmp/asterdock-agent-hook.cjs"));
 assert.equal(fs.readFileSync(files.claude,"utf8"),'{"custom":true}');
 assert.deepEqual(fs.readdirSync(d).sort(),["claude.json","codex.json"]);
});
test("setup backs up original bytes and removal retains unrelated settings",t=>{
 const d=temp(t),files={claude:path.join(d,"claude.json"),codex:path.join(d,"codex.json")};
 const raw='{ "custom": true }\n';fs.writeFileSync(files.claude,raw);
 change("install","claude",files,"/tmp/asterdock-agent-hook.cjs");
 assert.equal(readConfig(files.claude).value.custom,true);
 const backup=fs.readdirSync(d).find(x=>x.startsWith("claude.json.asterdock-backup-"));
 assert.equal(fs.readFileSync(path.join(d,backup),"utf8"),raw);
 change("remove","claude",files);
 assert.deepEqual(readConfig(files.claude).value,{custom:true});
});
test("removal clears only the selected agent, not unrelated files",t=>{
 const d=temp(t),a=summarize(input,"Stop","claude"),b=summarize(input,"Stop","codex");
 writeSnapshot(d,a);writeSnapshot(d,b);fs.writeFileSync(path.join(d,"unrelated.txt"),"keep");
 clearActivity(["claude"],d);
 assert.deepEqual(fs.readdirSync(d).sort(),[b.id+".json","unrelated.txt"].sort());
});
test("unsafe shell expansion paths are rejected instead of being interpolated",()=>{
 assert.throws(()=>modified({},"claude",true,"C:/bad%PATH%/asterdock-agent-hook.cjs","/node"));
});
