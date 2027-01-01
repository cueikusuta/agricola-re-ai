"use strict";
const assert = require("node:assert/strict");
const {test} = require("node:test");
const {start,richOccupation,playOccupation,playMinor,finishHarvest} = require("./support/verify-batch24.cjs");
const {BASE,loadSaveText} = require("./support/verify-batch2.cjs");

const CARD="D027", SETUP="E2E_SETUP_D027_WEB";
const owner=v=>v.public.players[0];
const total=xs=>xs.reduce((a,b)=>a+b,0);
const finalHarvest=v=>[4,7,9,11,13,14].includes(v.public.round) &&
  total(v.public.workers_placed)+1===total(v.public.work_quota);
const quiet=["day_laborer","fishing","forest","clay_pit","reed_bank","grain_seeds",
  "resource_market","western_quarry","eastern_quarry","meeting_place"];
const url=p=>new URL(p,BASE).href;

async function state(ctx) {
  const response=await ctx.page.request.get(url("/api/state"));
  assert.ok(response.ok(),await response.text());return response.json();
}
async function postUi(ctx,path,click) {
  const [request,result]=await Promise.all([
    ctx.page.waitForRequest(r=>new URL(r.url()).pathname===path&&r.method()==="POST"),
    ctx.uiPost(path,click),
  ]);
  assert.equal(result.ok,true,result.text);
  return {view:result.view,payload:request.postDataJSON()};
}

async function reach(ctx,v,source,target,last,ui) {
  const play=(space,detail="None")=>ctx.api("/api/play",{space,detail});
  for(let i=0;i<48;i++){
    if(v.decision || v.public.finished || v.public.round>11) return null;
    if(v.harvest){v=await finishHarvest(ctx.api,v);continue;}
    const p=owner(v),hasSetup=p.played_cards.includes(SETUP),hasCard=p.played_cards.includes(CARD);
    const hasMajor=p.improvements.includes(source),market=v.public.improvement_market;
    if(!market.includes(target)||(!hasMajor&&!market.includes(source)))return null;
    if(!hasSetup&&v.hand.includes(SETUP)&&v.legal.includes("lessons")&&!finalHarvest(v)){
      v=ui?await playOccupation(ctx,SETUP):await play("lessons",{PlayOccupation:{card_id:SETUP}});
      continue;
    }
    // Prefer the ordinary Minor Improvement choice on Major Improvement to
    // avoid changing the start player just to play D027.
    if(hasSetup&&!hasCard&&v.hand.includes(CARD)&&!finalHarvest(v)){
      const space=["major_improvement","meeting_place"].find(x=>v.legal.includes(x));
      if(space){
        v=ui?await playMinor(ctx,CARD,space):await play(space,{PlayMinor:{card_id:CARD}});
        continue;
      }
    }
    if(hasCard&&!hasMajor&&v.legal.includes("major_improvement")&&!finalHarvest(v)){
      if(ui){
        await ctx.reload();await ctx.openSpace("major_improvement");
        await ctx.page.locator("#buyKind").selectOption("major");
        await ctx.page.locator("#buy").selectOption(source);
        v=(await postUi(ctx,"/api/play",()=>ctx.page.locator("#confirm").click())).view;
      }else v=await play("major_improvement",{Buy:{improvement:source,instant_bake:0}});
      continue;
    }
    if(hasCard&&hasMajor&&p.house==="wood"&&p.supply.clay>=2&&p.supply.reed>=1&&
       v.legal.includes("house_redevelopment")&&finalHarvest(v)===last)return v;
    // With the ordinary CPU choosing its own spaces, seat zero usually starts
    // and thus cannot be the last worker at equal family sizes. For the final
    // boundary, create a real third family member; do not inject turn state.
    if(last&&hasSetup&&hasCard&&hasMajor&&p.family===2){
      const roomCount=p.farm.filter(c=>c.tile==="Room").length;
      const sites=v.detail_hints?.farm_expansion?.room_cells??[];
      if(roomCount===2&&v.legal.includes("farm_expansion")&&sites.length>0&&
         p.supply.wood>=5&&p.supply.reed>=2){
        v=await play("farm_expansion",{Build:{rooms:[sites[0]],stables:[]}});
        continue;
      }
      if(roomCount>2&&v.legal.includes("family_growth_with_room")){
        v=await play("family_growth_with_room");continue;
      }
    }
    const space=quiet.find(x=>v.legal.includes(x));
    if(!space)return null;
    v=await play(space);
    // An unrelated offer is not a valid fixture; never dismiss D027.
    if(v.decision)return null;
  }
  return null;
}

for(const [source,target,last] of [["joinery","pottery",false],["pottery","basketry",true]]){
  test("D027: real "+source+" to "+target+" after "+(last?"harvest-final":"ordinary")+
    " renovation, accept/decline and canonical replay",{timeout:360000},async t=>{
    const ctx=await start(t,{players:2,cardIds:[CARD,SETUP],
      definitions:{[SETUP]:richOccupation(SETUP,[],{food:30,wood:10,clay:10,stone:10,reed:10})}});
    const reset=seed=>ctx.api("/api/new",{players:2,seed,budget:1,card_set:ctx.deal.card_set});
    let seed=null;
    for(let trial=ctx.seed;trial<ctx.seed+160;trial++){
      const v=await reset(trial);
      if(!v.hand.includes(CARD)||!v.hand.includes(SETUP))continue;
      if(await reach(ctx,v,source,target,last,false)){seed=trial;break;}
    }
    assert.ok(seed!==null,"legitimate paid improvement and the required actual renovation turn");
    const v=await reach(ctx,await reset(seed),source,target,last,true);
    assert.ok(v,"actual UI setup reaches the same legal turn");
    const before=owner(v),market=v.public.improvement_market;
    assert.equal(finalHarvest(v),last);
    assert.equal(before.house,"wood");
    assert.ok(before.played_cards.includes(CARD)&&before.improvements.includes(source));
    assert.ok(!before.improvements.includes(target)&&market.includes(target)&&!market.includes(source));
    assert.equal(v.public.active_player,0);
    const rooms=before.farm.filter(c=>c.tile==="Room").length;
    const saved=(await ctx.api("/api/save",{})).save_text;
    for(const accept of [false,true]){
      const start=await loadSaveText(ctx,saved);
      assert.deepEqual(start.public,v.public);
      await ctx.openSpace("house_redevelopment");
      // Explicitly choose renovation without purchasing a bonus improvement.
      await ctx.page.locator("#buy").selectOption("");
      const placed=await postUi(ctx,"/api/play",()=>ctx.page.locator("#confirm").click());
      assert.equal(placed.payload.space,"house_redevelopment");
      const offer=placed.view.decision;
      assert.equal(offer?.type,"d027_retraining_swap");
      assert.deepEqual(offer.options,[{index:0,source,target}]);
      for(const bad of [
        {decision_id:offer.decision_id+1,option:0},
        {decision_id:offer.decision_id,option:1},
        {decision_id:offer.decision_id,option:0,extra:true},
      ]){
        const old=await state(ctx);
        const response=await ctx.page.request.post(url("/api/decision"),{data:bad});
        assert.equal(response.ok(),false);
        assert.deepEqual(await state(ctx),old,"invalid answer leaves the pending and state unchanged");
      }
      const answered=await postUi(ctx,"/api/decision",()=>ctx.page.locator(accept?"#d027Option_0":"#d027Decline").click());
      assert.deepEqual(answered.payload,{decision_id:offer.decision_id,option:accept?0:null});
      let end=answered.view;
      function check(p) {
        assert.equal(p.house,"clay");
        assert.equal(p.improvements.includes(source),!accept);
        assert.equal(p.improvements.includes(target),accept);
        assert.equal(p.supply.clay,before.supply.clay-rooms,"only the renovation's clay is charged");
        assert.equal(p.supply.reed,before.supply.reed-1,"only renovation's reed is charged");
        assert.equal(p.supply.wood,before.supply.wood,"no additional wood cost");
        assert.equal(p.supply.stone,before.supply.stone,"no additional stone cost");
      }
      if(last){
        assert.equal(end.harvest?.phase,"feeding");
        check(end.harvest.preview.players[0]);
        assert.equal(end.harvest.preview.improvement_market.includes(source),accept);
        assert.equal(end.harvest.preview.improvement_market.includes(target),!accept);
        end=await finishHarvest(ctx.api,end);
        assert.equal(end.public.round,v.public.round+1);
      }
      check(owner(end));
      assert.equal(end.decision,null);
      assert.equal(end.public.improvement_market.includes(source),accept);
      assert.equal(end.public.improvement_market.includes(target),!accept);
      const raw=(await ctx.api("/api/save",{})).save_text;
      assert.deepEqual((await loadSaveText(ctx,raw)).public,end.public);
      assert.equal((await ctx.api("/api/save",{})).save_text,raw,"canonical replay and identical re-save");
    }
    assert.deepEqual(ctx.errors,[]);
  });
}
