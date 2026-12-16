"use strict";
const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const {gunzipSync} = require("node:zlib");
const {test}=require("node:test");
const {chromium}=require("playwright-core");
const url=process.env.AGRICOLA_WEB_URL || "http://127.0.0.1:8787/";
const old=JSON.parse(gunzipSync(fs.readFileSync(path.join(__dirname,"fixtures/a139-web-saves.json.gz"))));
const fixtures=JSON.parse(gunzipSync(fs.readFileSync(path.join(__dirname,"fixtures/a020-web-saves.json.gz"))));
const endpoint=(p)=>new URL(p,url).href;
const waitPost=(page,path)=>page.waitForResponse(r=>r.url()===endpoint(path)&&r.request().method()==="POST");
const read=async page=>(await page.request.get(endpoint("/api/state"))).json();
async function exportSave(page) {
  const r=await page.request.post(endpoint("/api/save"),{data:{}});
  assert.equal(r.ok(),true,await r.text());
  return (await r.json()).save_text;
}
async function load(page, name, isText=false) {
  await page.waitForFunction(()=>state!==null&&!busy);
  const sent=waitPost(page,"/api/load");
  const bytes=isText?Buffer.from(name):Buffer.from(fixtures[name]);
  await page.locator("#loadGame").setInputFiles({name:"fixture.json",mimeType:"application/json",buffer:bytes});
  const r=await sent;
  assert.ok(r.ok(),await r.text());
  await page.waitForFunction(()=>document.querySelector("#saveStatus").textContent.startsWith("読み込みました"));
  return r.json();
}
async function openCard(page,id="A020",space="meeting_place"){
 const tile=page.locator(`#actions button[data-space="${space}"]`);
 for(let count=0;count<8&&!await tile.isVisible();++count){
   const next=page.locator("#actionNav").getByRole("button",{name:"次へ",exact:true});
   assert.ok(await next.isEnabled());
   await next.click();
 }
 await tile.click();
 if(space==="major_improvement")await page.locator("#buyKind").selectOption("minor");
 await page.locator("#minor").selectOption(id);
}
async function submit(page,endpointName,ok){
 const sent=waitPost(page,endpointName);
 await page.locator("#confirm").click();
 const r=await sent;assert.equal(r.ok(),ok,await r.text());
 if(ok)await page.locator("#editor").waitFor({state:"hidden"});
 return r.json();
}
async function preview(page,legal) {
 const sent=waitPost(page,"/api/preview");
 await page.locator("#actionPreview").click();
 const r=await sent;
 assert.deepEqual(await r.json(),{legal});
}
function fields(p){return p.farm.map((c,i)=>[c.tile,i]).filter(([x])=>x&&typeof x==="object"&&Object.hasOwn(x,"Field")).map(([,i])=>i);}
function unchanged(a,b){assert.deepEqual({p:a.public,h:a.hand,l:a.last_actions},{p:b.public,h:b.hand,l:b.last_actions});}
async function choose(page,n){
 if(!n){await page.locator("#a020Decline").click();return;}
 await page.locator('#farmPicker [data-cell="14"]').click();
 if(n===2)await page.locator('#farmPicker [data-cell="13"]').click();
 if(n===2)assert.ok(await page.locator('#farmPicker [data-cell="12"]').isDisabled());
}
test("A020: exact early costs and explicit farm placement",async t=>{
 const chromeBin=process.env.AGRICOLA_CHROME_BIN;
 const browser=await chromium.launch({...(chromeBin?{executablePath:chromeBin}:{channel:"chrome"}),headless:true});
 try {
  for(const [fixture,n] of [["normal",0],["normal",1],["normal",2],["final",2]]){
   await t.test(fixture+" "+n+" chosen fields",async()=>{
    const p=await browser.newPage();try{
     await p.goto(url);
     const initial=await load(p,fixture), bytes=await exportSave(p);
     await openCard(p);
     assert.ok(await p.locator('#farmPicker [data-cell="0"]').isDisabled());
     await choose(p,n);await preview(p,true);unchanged(await read(p),initial);
     await p.locator("#cancel").click();assert.equal(await exportSave(p),bytes);
     await openCard(p);await choose(p,n);
     let done=await submit(p,"/api/play",true);
     const expectFields=n===0?[]:n===1?[14]:[13,14];
     if(fixture==="final"){
      assert.equal(initial.public.round,4);
      assert.equal(done.harvest.phase,"feeding");unchanged(done,initial);
      assert.deepEqual(fields(done.harvest.preview.players[0]),expectFields);
      for(const phase of ["feeding","breeding"]){
       assert.equal(done.harvest.phase,phase);
       await p.getByRole("button",{name:"収穫の詳細を指定",exact:true}).click();
       done=await submit(p,"/api/harvest",true);
      }
      assert.equal(done.public.round,5);
     }
     assert.equal(done.harvest,null);
     assert.deepEqual(fields(done.public.players[0]),expectFields);
     assert.ok(done.public.players[0].played_cards.includes("A020"));
     assert.equal(initial.public.players[0].supply.grain-done.public.players[0].supply.grain,1);
     const saved=await exportSave(p);
     unchanged(await load(p,saved,true),done);
    }finally{await p.close();}
   });
  }
  for(const [fixture,round,space,chosen,prior] of [
   ["almanac",5,"meeting_place",[9,8],[14]],
   ["almanac_final",4,"major_improvement",[14,13],[]],
  ])for(const paid of [false,true]){
   await t.test("R"+round+" A020 then E018 paid="+paid,async()=>{
    const p=await browser.newPage();try{
     await p.goto(url);
     const initial=await load(p,fixture), before=await exportSave(p);
     assert.equal(initial.public.round,round);
     await openCard(p,"A020",space);
     for(const cell of chosen)await p.locator(`#farmPicker [data-cell="${cell}"]`).click();
     await preview(p,true);
     const waiting=await submit(p,"/api/play",true);
     assert.equal(waiting.decision.type,"paid_plow");
     unchanged(waiting,initial);
     assert.ok(await p.locator("#saveGame").isDisabled());
     for(const cell of [...chosen,...prior])assert.ok(!waiting.decision.valid_sites.includes(cell));
     const firstId=waiting.decision.decision_id;
     const cancelled=waitPost(p,"/api/decision");
     await p.locator("#cancelPaidPlow").click();assert.ok((await cancelled).ok());
     await p.waitForFunction(()=>!busy);
     assert.equal(await exportSave(p),before);
     await openCard(p,"A020",space);
     for(const cell of chosen)await p.locator(`#farmPicker [data-cell="${cell}"]`).click();
     const retry=await submit(p,"/api/play",true);
     assert.notEqual(retry.decision.decision_id,firstId);
     const cell=retry.decision.valid_sites.at(-1);
     const rejected=await p.request.post(endpoint("/api/decision"),{data:{paid_plow:true,decision_id:firstId,cell}});
     assert.ok(!rejected.ok());unchanged(await read(p),initial);
     await p.locator("#paidPlowDecision").click();
     await p.locator("#paidPlowCell").selectOption(paid?String(cell):"decline");
     let done=await submit(p,"/api/decision",true);
     assert.equal(done.decision,null);
     const expected=[...chosen,...prior,...(paid?[cell]:[])].sort((a,b)=>a-b);
     if(round===4){
      for(const phase of ["feeding","breeding"]){
       assert.equal(done.harvest.phase,phase);
       unchanged(done,initial);
       assert.deepEqual(fields(done.harvest.preview.players[0]),expected);
       await p.getByRole("button",{name:"収穫の詳細を指定",exact:true}).click();
       done=await submit(p,"/api/harvest",true);
      }
      assert.equal(done.public.round,5);
     }
     assert.deepEqual(fields(done.public.players[0]),expected);
     const save=await exportSave(p);
     unchanged(await load(p,save,true),done);
    }finally{await p.close();}
   });
  }
  await t.test("old save without A020 and missing R5 food",async()=>{
   const p=await browser.newPage();try{
    await p.goto(url);
    const legacy=await load(p,old.both,true);assert.ok(!legacy.hand.includes("A020"));
    const bytes=await exportSave(p);unchanged(await load(p,bytes,true),legacy);
    const shortage=await load(p,"no_food");assert.equal(shortage.public.round,5);
    const frozen=await exportSave(p);
    const meeting=p.locator('#actions button[data-space="meeting_place"]');
    for(let k=0;k<8&&!await meeting.isVisible();k++){
      await p.locator("#actionNav").getByRole("button",{name:"次へ",exact:true}).click();
    }
    await meeting.click();
    assert.equal(await p.locator('#minor option[value="A020"]').count(),0);
    await p.locator("#cancel").click();
    if((shortage.detail_hints.meeting_place.minors||[]).length) {
     assert.ok(!shortage.detail_hints.meeting_place.minors.includes("A020"));
    }
    const r=await p.request.post(endpoint("/api/play"),{data:{space:"meeting_place",detail:{PlayMinorWithPlow:{card_id:"A020",cells:[14]}}}});
    assert.equal(r.ok(),false);
    assert.equal(await exportSave(p),frozen);
   }finally{await p.close();}
  });
 }finally{await browser.close();}
});
