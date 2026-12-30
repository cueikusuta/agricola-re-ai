"use strict";
const assert=require("node:assert/strict");
const {test}=require("node:test");
const {driveUntil,finishHarvest,playMinor,playOccupation,saveReload,setupOccupation,start}=
 require("./support/verify-batch7.cjs");
const {openHarvestEditor,confirmHarvestUi}=require("./support/verify-batch15.cjs");
const id="D076";
const owner=v=>v.public.players[0];
const actor=v=>(v.harvest?.preview??v.public).players[0];
const ready=(v,s)=>v.public.active_player===0&&v.legal.includes(s)&&!v.harvest&&!v.decision;
const quiet=v=>{
 const space=["reed_bank","clay_pit","forest","western_quarry","eastern_quarry","grain_seeds"]
  .find(s=>v.legal.includes(s));
 return space?[space,"None"]:null;
};
for(const zero of [true,false]){
 test("D076 Social Benefits: real feeding "+(zero?"no food":"food remains")+", exact wood/clay and replay",{timeout:360000},async t=>{
  const setup="E2E_SETUP_D076";
  const ctx=await start(t,{players:2,cardIds:[id,setup],
   definitions:{[setup]:setupOccupation(setup,{reed:3,food:zero?0:20})}});
  let view=await driveUntil(ctx.api,ctx.view,v=>ready(v,"lessons"),quiet);
  view=await playOccupation(ctx,setup);
  view=await driveUntil(ctx.api,view,v=>ready(v,"meeting_place"),quiet);
  const reed=owner(view).supply.reed;
  view=await playMinor(ctx,id);
  assert.ok(actor(view).played_cards.includes(id));
  assert.equal(actor(view).supply.reed,reed-1);
  // Follow the actual committed round sequence; no farm/supply injection.
  for(let i=0;i<100&&!view.harvest;i++){
   assert.equal(view.decision,null);
   const a=quiet(view);assert.ok(a,"safe non-food worker action");
   view=await ctx.api("/api/play",{space:a[0],detail:a[1]});
  }
  assert.equal(view.harvest?.phase,"feeding");
  const pre=view.harvest.preview.players[0],owed=pre.family*2;
  assert.equal(pre.family,2);
  if(zero)assert.ok(pre.supply.food<=owed);
  else assert.ok(pre.supply.food>owed);
  await openHarvestEditor(ctx.page);
  const fed=await confirmHarvestUi(ctx.page);
  assert.equal(fed.ok,true,fed.text);
  const done=await finishHarvest(ctx.api,fed.view);
  const after=owner(done);
  assert.equal(after.supply.food,Math.max(0,pre.supply.food-owed));
  assert.equal(after.supply.wood,pre.supply.wood+Number(zero));
  assert.equal(after.supply.clay,pre.supply.clay+Number(zero));
  const raw=JSON.parse((await ctx.api("/api/save",{})).save_text);
  await saveReload(ctx,loaded=>assert.deepEqual(loaded.public,done.public));
  const again=JSON.parse((await ctx.api("/api/save",{})).save_text);
  assert.equal(again.game.log.integrity_hash,raw.game.log.integrity_hash);
  assert.deepEqual(ctx.errors,[]);
 });
}
