"use strict";
const assert = require("node:assert/strict");
const {test} = require("node:test");
const {FEED} = require("./support/verify-batch7.cjs");
const {playMinor, playOccupation, richOccupation, start} =
  require("./support/verify-batch25.cjs");
const {BASE, loadSaveText} = require("./support/verify-batch2.cjs");
const CARD="E058", SETUP="E2E_SETUP_E058_TRUE";
const owner=v=>(v.public??v).players[0];
const field=p=>p.farm[14].tile?.Field;
const sheep=p=>p.pastures.filter(x=>x.animal==="sheep").reduce((n,x)=>n+x.quantity,0);

async function clickPost(ctx, endpoint, click) {
  const [sent, result] = await Promise.all([
    ctx.page.waitForRequest(r => r.method() === "POST" && new URL(r.url()).pathname === endpoint),
    ctx.uiPost(endpoint, click),
  ]);
  assert.equal(result.ok, true, result.text);
  return {view:result.view,payload:sent.postDataJSON()};
}
async function settle(ctx,v) {
  for(let i=0;i<10&&(v.harvest||v.decision);i++){
    if(v.decision){
      assert.equal(v.decision.type,"cube_cutter");
      v=await ctx.api("/api/decision",{cube_cutter:true,decision_id:v.decision.decision_id,confirmed:false});
    }else{
      const stage=typeof v.harvest.decision_id==="number"?{cube_cutter:true,decision_id:v.harvest.decision_id}:{};
      const births=(v.breeding_hints?.eligible??[]).map(x=>({species:x.species,destination:"Discard"}));
      v=await ctx.api("/api/harvest",v.harvest.phase==="feeding"?{...stage,feeding:FEED}:{...stage,breeding:{births}});
    }
  }
  assert.equal(v.harvest,null);
  assert.equal(v.decision,null);
  return v;
}
async function ready(ctx){
  let v=ctx.view;
  for(let i=0;i<300&&!v.public.finished;i++){
    const p=owner(v);
    if(v.harvest||v.decision){
      if(v.harvest?.phase==="feeding"&&v.harvest.e058_skip_available&&p.played_cards.includes("C098")&&
         field(p)?.crop==="grain"&&field(p).remaining>=2&&sheep(p)===2&&p.pastures[0].cells.length===2)return v;
      v=await settle(ctx,v);continue;
    }
    const occ=[SETUP,"C098"].find(id=>v.hand.includes(id)&&!p.played_cards.includes(id));
    if(occ&&v.legal.includes("lessons")){v=await playOccupation(ctx,occ);continue;}
    if(v.hand.includes(CARD)){
      const space=["meeting_place","major_improvement"].find(id=>v.legal.includes(id));
      if(space){v=await playMinor(ctx,CARD,space);continue;}
    }
    if(!field(p)&&v.legal.includes("farmland")){
      v=await ctx.api("/api/play",{space:"farmland",detail:{Plow:{cell:14}}});continue;
    }
    if(field(p)&&(!field(p).crop||field(p).remaining===0)&&p.supply.grain>0&&v.legal.includes("grain_utilization")&&
        v.public.workers_placed[0]+1<v.public.work_quota[0]){
      v=await ctx.api("/api/play",{space:"grain_utilization",detail:{Sow:{plantings:[{cell:14,crop:"grain",extra:false}],bake:0}}});continue;
    }
    if(!p.pastures.length&&p.supply.wood>=6&&v.legal.includes("fencing")){
      v=await ctx.api("/api/play",{space:"fencing",detail:{Fence:{pastures:[[2,3]]}}});continue;
    }
    const pile=v.public.animal_accumulations?.sheep_market??0;
    if(p.pastures.length&&sheep(p)<2&&pile>0&&v.legal.includes("sheep_market")&&
       v.public.workers_placed[0]+1<v.public.work_quota[0]){
      const count=Math.min(pile,2-sheep(p));
      v=await ctx.api("/api/play",{space:"sheep_market",detail:{Animals:{animal:"sheep",to_pastures:[[p.pastures[0].id,count]],to_stables:[],to_cards:[],pet:false,cook:0,discard:pile-count}}});continue;
    }
    const space=["day_laborer","fishing","reed_bank","clay_pit","grain_seeds","meeting_place","forest"].find(id=>v.legal.includes(id));
    assert.ok(space,"legal quiet work");
    v=await ctx.api("/api/play",{space,detail:"None"});
  }
  throw Error("E058 real planted field and sheep pair harvest not reached");
}
for(const skip of [true,false]){
 test("E058: "+(skip?"skip suppresses own C098 and breeding":"decline keeps field C098 and breeding")+" and actual replay",{timeout:360000},async t=>{
  const ctx=await start(t,{
    players:2,cardIds:[CARD,"C098",SETUP],
    definitions:{[SETUP]:richOccupation(SETUP,[],{food:30,wood:15,grain:10})},
  });
  let v=await ready(ctx);
  const before=owner(v),beforeField=field(before).remaining,rd=v.public.round;
  const owed=v.feeding_hints.owed_food;
  // The last worker must not be a crop or wood action: the driver has already
  // established the planted field, holdings and card before staging harvest.
  const normalQuote=owner(v.harvest.preview);
  assert.ok(normalQuote.supply.food>=owed+1);
  assert.equal(sheep(normalQuote),2);
  assert.equal(field(normalQuote).remaining,beforeField-1);
  await ctx.reload();
  await ctx.page.getByRole("button",{name:"収穫の詳細を指定",exact:true}).click();
  assert.equal(await ctx.page.locator("#e058Skip").isChecked(),false);
  if(skip)await ctx.page.locator("#e058Skip").check();
  let sent=await clickPost(ctx,"/api/harvest",()=>ctx.page.locator("#confirm").click());
  assert.equal(sent.payload.feeding.e058_skip_field_and_breeding,skip?true:undefined);
  v=sent.view;
  if(!skip){
    assert.equal(v.decision?.source_card,"C098");
    v=(await clickPost(ctx,"/api/decision",()=>ctx.page.locator("#declineCubeCutter").click())).view;
  }else assert.equal(v.decision,null,"skipped field cannot grant a C098 offer");
  assert.equal(v.harvest?.phase,"breeding");
  const staged=owner(v.harvest.preview);
  assert.equal(field(staged).remaining,skip?beforeField:beforeField-1);
  assert.equal(staged.supply.grain,normalQuote.supply.grain-Number(skip));
  assert.equal(staged.supply.food,normalQuote.supply.food-owed+Number(skip));
  assert.equal(sheep(staged),2);
  await ctx.reload();
  await ctx.page.getByRole("button",{name:"収穫の詳細を指定",exact:true}).click();
  if(skip){
    assert.equal(v.harvest.e058_skipped,true);
    assert.equal(await ctx.page.locator("#birth_sheep").count(),0);
    const endpoint=new URL("/api/harvest",BASE).href;
    const stateURL=new URL("/api/state",BASE).href;
    const snapshot=await (await ctx.page.request.get(stateURL)).json();
    const stage=typeof v.harvest.decision_id==="number"?{cube_cutter:true,decision_id:v.harvest.decision_id}:{};
    const response=await ctx.page.request.post(endpoint,{data:{...stage,breeding:{births:[{species:"sheep",destination:{Pasture:staged.pastures[0].id}}]}}});
    assert.equal(response.ok(),false);
    assert.match(await response.text(),/E058 skipped breeding requires an empty plan/);
    assert.deepEqual(await (await ctx.page.request.get(stateURL)).json(),snapshot);
  }else await ctx.page.locator("#birth_sheep").selectOption("Pasture:"+staged.pastures[0].id);
  sent=await clickPost(ctx,"/api/harvest",()=>ctx.page.locator("#confirm").click());
  assert.equal(sent.payload.breeding.births.length,skip?0:1);
  v=sent.view;
  assert.equal(v.public.round,rd+1);
  assert.equal(sheep(owner(v)),skip?2:3);
  assert.equal(field(owner(v)).remaining,skip?beforeField:beforeField-1);
  assert.equal(owner(v).supply.food,staged.supply.food);
  const saved=(await ctx.api("/api/save",{})).save_text;
  assert.deepEqual((await loadSaveText(ctx,saved)).public,v.public);
  assert.equal((await ctx.api("/api/save",{})).save_text,saved);
  assert.deepEqual(ctx.errors,[]);
 });
}
