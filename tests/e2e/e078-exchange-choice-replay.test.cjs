"use strict";
const assert = require("node:assert/strict");
const {test} = require("node:test");
const {driveUntil, idle, playMinor, playOccupation, richOccupation, start} =
  require("./support/verify-batch24.cjs");
const {BASE, loadSaveText} = require("./support/verify-batch2.cjs");
const setupIds=["E2E_SETUP_E078_A","E2E_SETUP_E078_B","E2E_SETUP_E078_C"];
const owner=v=>v.public.players[0];
const goods=["wood","clay","reed","stone","food","grain","vegetable"];
async function reject(ctx,v,exchanges){
  const read=async ()=>(await ctx.page.request.get(new URL("/api/state",BASE).href)).json();
  const before=await read();
  const response=await ctx.page.request.post(new URL("/api/decision",BASE).href,{
    data:{decision_id:v.decision.decision_id,confirmed:true,exchanges},
  });
  assert.equal(response.ok(),false);
  assert.deepEqual(await read(),before);
}
async function clickPost(ctx,click){
  const [sent,result]=await Promise.all([
    ctx.page.waitForRequest(r=>r.method()==="POST"&&new URL(r.url()).pathname==="/api/decision"),
    ctx.uiPost("/api/decision",click),
  ]);
  assert.equal(result.ok,true,result.text);
  return {view:result.view,payload:sent.postDataJSON()};
}
for(const exchanges of [[["wood","clay"],["wood","reed"],["stone","clay"],["reed","stone"]],[["clay","stone"]],[]]){
 test("E078: true on-play "+exchanges.length+" building-resource exchange and canonical replay",{timeout:360000},async t=>{
  const ctx=await start(t,{players:2,cardIds:["E078",...setupIds],
    definitions:Object.fromEntries(setupIds.map(id=>[id,richOccupation(id)]))});
  let v=ctx.view;
  for(const id of setupIds){
   v=await driveUntil(ctx.api,v,x=>x.legal.includes("lessons")&&x.public.active_player===0&&
      !x.decision&&!x.harvest&&x.hand.includes(id),idle,700);
   v=await playOccupation(ctx,id);
   assert.ok(owner(v).played_cards.includes(id));
  }
  // Avoid a harvest boundary in the first dedicated proof; the normal
  // MeetingPlace action and all paid occupations use the actual engine.
  v=await driveUntil(ctx.api,v,x=>x.legal.includes("meeting_place")&&x.public.active_player===0&&
    x.public.workers_placed[0]+1<x.public.work_quota[0]&&!x.decision&&!x.harvest&&x.hand.includes("E078"),idle,700);
  const initial=owner(v).supply;
  // Meeting Place grants the actual accumulated food (zero when no pile),
  // not an unconditional food. The exchange itself is free.
  const meetingFood=v.public.accumulations?.meeting_place??0;
  v=await playMinor(ctx,"E078");
  assert.ok(owner(v).played_cards.includes("E078"));
  assert.equal(v.decision?.source_card,"E078");
  assert.equal(v.decision?.action,"building_resource_exchange");
  const before=owner(v).supply;
  for(const good of ["wood","clay","reed","stone"])assert.equal(before[good],initial[good]);
  assert.equal(before.food,initial.food+meetingFood);
  await reject(ctx,v,Array.from({length:5},()=>["wood","clay"]));
  await reject(ctx,v,[["food","stone"]]);
  await reject(ctx,v,[["wood","wood"]]);
  await ctx.reload();
  for(let i=0;i<exchanges.length;i++){
   await ctx.page.locator("#e078_give_"+i).selectOption(exchanges[i][0]);
   await ctx.page.locator("#e078_receive_"+i).selectOption(exchanges[i][1]);
  }
  const post=await clickPost(ctx,()=>ctx.page.locator(exchanges.length?"#e078Exchange":"#e078Decline").click());
  assert.equal(post.payload.confirmed,exchanges.length>0);
  if(exchanges.length)assert.deepEqual(post.payload.exchanges,exchanges);
  v=post.view;
  assert.equal(v.decision,null);
  for(const good of goods){
   const delta=exchanges.filter(([,to])=>to===good).length-exchanges.filter(([from])=>from===good).length;
   assert.equal(owner(v).supply[good],before[good]+delta,good);
  }
  assert.ok(owner(v).played_cards.includes("E078"));
  const saved=(await ctx.api("/api/save",{})).save_text;
  assert.deepEqual((await loadSaveText(ctx,saved)).public,v.public);
  assert.equal((await ctx.api("/api/save",{})).save_text,saved);
  assert.deepEqual(ctx.errors,[]);
 });
}
