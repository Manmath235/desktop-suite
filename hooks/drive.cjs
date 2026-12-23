"use strict";
// Direct, metadata-only Google Drive integration. No cloud proxy or embedded credentials.
const fs=require("node:fs"),path=require("node:path"),os=require("node:os"),http=require("node:http"),crypto=require("node:crypto"),{spawnSync}=require("node:child_process");
const AUTH="https://accounts.google.com/o/oauth2/v2/auth",TOKEN="https://oauth2.googleapis.com/token",REVOKE="https://oauth2.googleapis.com/revoke",API="https://www.googleapis.com/drive/v3/",SCOPE="https://www.googleapis.com/auth/drive.metadata.readonly";
const SLOTS=["work","personal"];
function slot(s){if(!SLOTS.includes(s))throw Error("Select Work or Personal.");return s}
function credentials(p){
 if(typeof p!=="string"||!p||!fs.statSync(p).isFile()||fs.statSync(p).size>65536)throw Error("Select a Google Desktop OAuth client JSON file.");
 let j;try{j=JSON.parse(fs.readFileSync(p,"utf8").replace(/^\uFEFF/,"")).installed}catch{throw Error("The selected OAuth client file is not valid JSON.")}
 if(!j||typeof j.client_id!=="string"||!/^[A-Za-z0-9_.-]+\.apps\.googleusercontent\.com$/.test(j.client_id)||typeof j.client_secret!=="string"||!j.client_secret||j.client_secret.length>512)throw Error("A Desktop OAuth client JSON is required, not a web client or service account.");
 return {client_id:j.client_id,client_secret:j.client_secret};
}
function storeToken(action,s,data){
 slot(s);
 const exe=path.join(process.env.SystemRoot||"C:\\Windows","System32","WindowsPowerShell","v1.0","powershell.exe");
 const job=spawnSync(exe,["-NoLogo","-NoProfile","-NonInteractive","-File",path.resolve(__dirname,"../desktop/DriveToken.ps1"),"-Action",action,"-Slot",s],
 {input:data?JSON.stringify(data):"",encoding:"utf8",windowsHide:true,timeout:10000,maxBuffer:65536,shell:false});
 if(job.status!==0||job.error)throw Error("Windows credential protection is unavailable. No unencrypted token will be saved.");
 try{return job.stdout.trim()?JSON.parse(job.stdout.trim()):null}catch{throw Error("Stored Google credential record is invalid. Disconnect and reconnect.")}
}
function queryText(mode,q="",parent=""){
 const esc=s=>String(s).replace(/\\/g,"\\\\").replace(/'/g,"\\'");
 let filters=["trashed = false"];
 if(mode==="starred")filters.push("starred = true");
 if(mode==="shared")filters.push("sharedWithMe = true");
 if(mode==="folder"){
  if(!/^[A-Za-z0-9_-]{1,200}$/.test(parent))throw Error("Invalid folder ID.");
  filters.push("'"+parent+"' in parents");
 }
 if(mode==="search"&&q.trim())filters.push("name contains '"+esc(q.trim().slice(0,180))+"'");
 return filters.join(" and ");
}
function listURL(mode,q,parent,pageToken){
 const u=new URL(API+"files");u.searchParams.set("q",queryText(mode,q,parent));u.searchParams.set("fields","nextPageToken,incompleteSearch,files(id,name,mimeType,webViewLink,modifiedTime,viewedByMeTime,starred)");
 u.searchParams.set("pageSize","100");u.searchParams.set("spaces","drive");u.searchParams.set("supportsAllDrives","true");u.searchParams.set("includeItemsFromAllDrives","true");
 u.searchParams.set("orderBy",mode==="recent"?"viewedByMeTime desc":"modifiedTime desc");
 if(pageToken)u.searchParams.set("pageToken",pageToken);return u;
}
function safeLink(link,id,mime){
 try{const u=new URL(link);if(u.protocol==="https:"&&!u.username&&!u.password&&["drive.google.com","docs.google.com","sheets.google.com","slides.google.com"].includes(u.hostname)&&(!u.port||u.port==="443"))return u.href}catch{}
 if(!/^[A-Za-z0-9_-]{1,200}$/.test(id||""))return null;
 return mime==="application/vnd.google-apps.folder"?"https://drive.google.com/drive/folders/"+id:"https://drive.google.com/open?id="+id;
}
function normalize(f){
 if(!f||typeof f.name!=="string"||!/^[-_a-zA-Z0-9]{1,200}$/.test(f.id||""))return null;
 const name=f.name.replace(/[\u0000-\u001f\u007f\u202a-\u202e\u2066-\u2069]/g,"").slice(0,300);
 return {id:f.id,name,mimeType:f.mimeType||"",link:safeLink(f.webViewLink,f.id,f.mimeType),modifiedTime:f.modifiedTime||null,starred:f.starred===true};
}
async function jsonRequest(url,opts={}){
 let resp;
 try{resp=await fetch(url,{...opts,redirect:"error",signal:AbortSignal.timeout(18000)})}catch{throw Error("Unable to reach Google. Check network and try again.")}
 if(!resp.ok){const e=Error(resp.status===403?"Google denied access. Check Workspace policy, API enablement and consent.":resp.status===401?"Google authorization expired. Reconnect the account.":"Google request failed ("+resp.status+").");e.status=resp.status;throw e}
 try{return await resp.json()}catch{throw Error("Unexpected Google response.")}
}
function tokenExchange(params){return jsonRequest(TOKEN,{method:"POST",body:new URLSearchParams(params),headers:{"Content-Type":"application/x-www-form-urlencoded"}})}
function tokenRecord(j,client,prior){
 if(typeof j.access_token!=="string"||!j.access_token||!Number.isFinite(j.expires_in))throw Error("Invalid Google token response.");
 if(j.scope&&!j.scope.split(/\s+/).includes(SCOPE))throw Error("Drive metadata permission was not granted.");
 return {clientId:client.client_id,accessToken:j.access_token,refreshToken:j.refresh_token||prior?.refreshToken||null,expiresAt:Date.now()+j.expires_in*1000,account:prior?.account||null};
}
async function getToken(client,s,force=false){
 const old=storeToken("read",s);if(!old||old.clientId!==client.client_id)throw Error("Connect this account first.");
 if(!force&&old.expiresAt>Date.now()+60000)return old.accessToken;
 if(!old.refreshToken)throw Error("Google sign-in expired. Reconnect the account.");
 const j=await tokenExchange({...client,refresh_token:old.refreshToken,grant_type:"refresh_token"});
 const next=tokenRecord(j,client,old);storeToken("write",s,next);return next.accessToken;
}
function authParams(client,port,verifier,state){
 const redirect_uri="http://127.0.0.1:"+port+"/";
 const u=new URL(AUTH);for(const [k,v] of Object.entries({client_id:client.client_id,redirect_uri,response_type:"code",scope:SCOPE,access_type:"offline",prompt:"consent select_account",state,code_challenge:crypto.createHash("sha256").update(verifier).digest("base64url"),code_challenge_method:"S256"}))u.searchParams.set(k,v);
 return {url:u.href,redirect_uri};
}
function callback(req,state){
 if(req.method!=="GET")return null;
 let u;try{u=new URL(req.url,"http://127.0.0.1")}catch{return null}
 if(u.pathname!=="/"||u.searchParams.get("state")!==state)return null;
 if(u.searchParams.get("error"))return {error:true};
 const code=u.searchParams.get("code");return code&&code.length<4096?{code}:null;
}
function emit(o){process.stdout.write(JSON.stringify(o)+"\n")}
async function connect(client,s,notify=emit){
 const state=crypto.randomBytes(32).toString("base64url"),verifier=crypto.randomBytes(48).toString("base64url");
 let resolveCode,rejectCode;const codePromise=new Promise((r,j)=>{resolveCode=r;rejectCode=j});codePromise.catch(()=>{});
 let settled=false;
 const server=http.createServer((req,res)=>{
  const result=callback(req,state);
  res.setHeader("Content-Type","text/html; charset=utf-8");res.setHeader("Cache-Control","no-store");res.setHeader("Referrer-Policy","no-referrer");
  if(!result||settled){res.writeHead(400);res.end("Invalid or expired authorization request.");return}
  settled=true;res.end("<!doctype html><title>Return to desktop</title><p>Authorization response received. Return to the desktop application.</p>");
  if(result.error)rejectCode(Error("Google consent cancelled or denied."));else resolveCode(result.code);
 });
 server.requestTimeout=5000;server.headersTimeout=5000;server.maxConnections=5;
 let timer;try{
  await new Promise((resolve,reject)=>{server.once("error",reject);server.listen(0,"127.0.0.1",resolve)});
  const {url,redirect_uri}=authParams(client,server.address().port,verifier,state);
  notify({kind:"auth",url});
  timer=setTimeout(()=>rejectCode(Error("Sign-in timed out. Try again.")),120000);
  const code=await codePromise;
  const j=await tokenExchange({...client,code,code_verifier:verifier,redirect_uri,grant_type:"authorization_code"});
  const record=tokenRecord(j,client);
  try{const about=await jsonRequest(API+"about?fields=user(displayName,emailAddress)",{headers:{Authorization:"Bearer "+record.accessToken}});record.account=typeof about.user?.emailAddress==="string"?about.user.emailAddress.slice(0,200):null}catch{}
  storeToken("write",s,record);
  return {kind:"connected",account:record.account};
 }finally{clearTimeout(timer);server.closeAllConnections?.();server.close()}
}
async function listFiles(client,s,mode,q,parent){
 if(!["recent","starred","shared","search","folder"].includes(mode))throw Error("Unknown Drive view.");
 let token=await getToken(client,s);
 async function request(url){try{return await jsonRequest(url,{headers:{Authorization:"Bearer "+token}})}catch(e){if(e.status!==401)throw e;token=await getToken(client,s,true);return jsonRequest(url,{headers:{Authorization:"Bearer "+token}})}}
 let files=[],next=null,incomplete=false;
 for(let i=0;i<3;i++){const j=await request(listURL(mode,q,parent,next));files.push(...(j.files||[]).map(normalize).filter(Boolean));next=j.nextPageToken||null;incomplete||=j.incompleteSearch===true;if(!next)break}
 return {kind:"files",files,limited:!!next||incomplete};
}
async function disconnect(s){
 const old=storeToken("read",s);let revoked=true;
 try{if(old){const resp=await fetch(REVOKE,{method:"POST",body:new URLSearchParams({token:old.refreshToken||old.accessToken}),redirect:"error",signal:AbortSignal.timeout(12000)});revoked=resp.ok}}catch{revoked=false}
 finally{storeToken("delete",s)}
 return {kind:"disconnected",revoked};
}
async function main(){
 const [action,s]=process.argv.slice(2);slot(s);
 const chunks=[];let length=0;for await(const chunk of process.stdin){length+=chunk.length;if(length>65536)throw Error("Request too large.");chunks.push(chunk)}
 let input;try{input=JSON.parse(Buffer.concat(chunks).toString("utf8")||"{}")}catch{throw Error("Invalid Drive helper request.")}
 if(action==="disconnect")return disconnect(s);
 if(action==="status"){const t=storeToken("read",s);return {kind:"status",connected:!!t,account:t?.account||null}}
 const client=credentials(input.clientPath);
 if(action==="connect")return connect(client,s);
 if(action==="list")return listFiles(client,s,input.mode,input.q||"",input.parent||"");
 throw Error("Unknown Drive operation.");
}
if(require.main===module)main().then(emit).catch(e=>{emit({kind:"error",message:e.message.startsWith("ENOENT")?"OAuth client file is missing. Select it again.":e.message});process.exitCode=1});
module.exports={credentials,queryText,listURL,safeLink,normalize,authParams,callback,tokenRecord};
