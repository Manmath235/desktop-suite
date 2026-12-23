"use strict";
const {test}=require("node:test"),assert=require("node:assert/strict"),crypto=require("node:crypto"),fs=require("node:fs"),path=require("node:path"),os=require("node:os");
const drive=require("../hooks/drive.cjs");
const {queryText,listURL,safeLink,normalize,authParams,callback,tokenRecord,credentials}=drive;
const client={client_id:"test-123.apps.googleusercontent.com",client_secret:"fixture-secret"};
test("Drive searches exclude trash and escape quotes and backslashes",()=>{
 const q=queryText("search","Client's \\ SRS");
 assert.equal(q,"trashed = false and name contains 'Client\\'s \\\\ SRS'");
 assert.equal(queryText("starred"),"trashed = false and starred = true");
 assert.equal(queryText("shared"),"trashed = false and sharedWithMe = true");
 assert.equal(queryText("folder","","root"),"trashed = false and 'root' in parents");
 assert.throws(()=>queryText("folder","","abc' OR 1"),/Invalid folder/);
});
test("API list URL uses fixed host, shared drive flags, selected fields and page token",()=>{
 const u=listURL("recent","","","opaque-token");assert.equal(u.origin,"https://www.googleapis.com");
 assert.equal(u.pathname,"/drive/v3/files");assert.equal(u.searchParams.get("includeItemsFromAllDrives"),"true");assert.equal(u.searchParams.get("orderBy"),"viewedByMeTime desc");assert.equal(u.searchParams.get("pageToken"),"opaque-token");
 assert.doesNotMatch(u.searchParams.get("fields"),/content|exportLinks|permissions/);
});
test("Google link allowlist rejects external hosts, deceptive credentials and non-HTTPS",()=>{
 for(const link of ["http://drive.google.com/x","https://drive.google.com.evil.test/x","https://drive.google.com@evil.test/","https://evil.test@drive.google.com/x","javascript:alert(1)"])assert.equal(safeLink(link,"abc",""),"https://drive.google.com/open?id=abc");
 assert.equal(safeLink("https://docs.google.com/document/d/abc/edit","abc",""),"https://docs.google.com/document/d/abc/edit");
 assert.equal(safeLink(null,"bad id",""),null);
 assert.equal(safeLink(null,"abc","application/vnd.google-apps.folder"),"https://drive.google.com/drive/folders/abc");
});
test("normalize bounds display and omits arbitrary untrusted metadata",()=>{
 const n=normalize({id:"a1",name:"SRS\u202e",mimeType:"application/vnd.google-apps.document",secret:"must-not-copy"});
 assert.equal(n.name,"SRS");assert.equal(n.secret,undefined);
 assert.equal(normalize({id:"a/1",name:"bad"}),null);
});
test("OAuth uses loopback, PKCE S256, state, metadata scope only and no secret in URL",()=>{
 const v="a".repeat(64),s="fixture-state",{url,redirect_uri}=authParams(client,49151,v,s),u=new URL(url);
 assert.equal(u.origin,"https://accounts.google.com");assert.equal(redirect_uri,"http://127.0.0.1:49151/");
 assert.equal(u.searchParams.get("state"),s);assert.equal(u.searchParams.get("code_challenge_method"),"S256");
 assert.equal(u.searchParams.get("code_challenge"),crypto.createHash("sha256").update(v).digest("base64url"));
 assert.equal(u.searchParams.get("scope"),"https://www.googleapis.com/auth/drive.metadata.readonly");assert.doesNotMatch(url,/fixture-secret/);
});
test("callback rejects wrong state, route and method and accepts only matching code",()=>{
 assert.equal(callback({method:"GET",url:"/?state=wrong&code=abc"},"s"),null);
 assert.equal(callback({method:"GET",url:"/other?state=s&code=abc"},"s"),null);
 assert.equal(callback({method:"POST",url:"/?state=s&code=abc"},"s"),null);
 assert.deepEqual(callback({method:"GET",url:"/?state=s&code=abc"},"s"),{code:"abc"});
 assert.deepEqual(callback({method:"GET",url:"/?state=s&error=access_denied"},"s"),{error:true});
});
test("token record rejects missing consent and carries refresh token on refresh",()=>{
 assert.throws(()=>tokenRecord({access_token:"a",expires_in:3600,scope:"other"},client),/not granted/);
 const x=tokenRecord({access_token:"a2",expires_in:3600},client,{refreshToken:"r",account:"user@example.test"});
 assert.equal(x.clientId,client.client_id);assert.equal(x.refreshToken,"r");assert.equal(x.account,"user@example.test");
});
test("only Desktop OAuth client JSON accepted; service account is rejected",t=>{
 const dir=fs.mkdtempSync(path.join(os.tmpdir(),"drive-test-"));t.after(()=>fs.rmSync(dir,{recursive:true,force:true}));const p=path.join(dir,"client.json");
 fs.writeFileSync(p,JSON.stringify({installed:client}));assert.deepEqual(credentials(p),client);
 fs.writeFileSync(p,JSON.stringify({web:client}));assert.throws(()=>credentials(p),/Desktop OAuth client/);
});
