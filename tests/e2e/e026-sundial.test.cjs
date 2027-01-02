"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {openBrowser, client} = require("./optional-choice-helpers.cjs");

// Pool-held: E026 日時計 is implemented and unit-tested (the Web decision
// `e026_sow` exists), but the shared CardPool keeps it out of the Web
// implemented deal pool for 2/3/4 players. Without a pool entry the card
// cannot be obtained in the browser, so the Web test stays not_run.
test("E026: E026 日時計 stays out of the Web implemented deal pool for 2/3/4 players", {
  timeout: 120000,
}, async t => {
  const {page} = await openBrowser(t);
  const ui = client(page);
  for (const players of [2, 3, 4]) {
    const view = await ui.api("/api/new", {players, seed: 1, budget: 1, preset: "implemented"});
    const cardIds = view.card_definitions.map(card => card.id);
    assert.ok(!cardIds.includes("E026"),
      "E026 stays held out of the " + players + "-player implemented pool");
  }
});


// Controlled deal only; the real E026 definition is separately pinned by the
// Rust card definition test. The ordinary deal hold above must remain.
const {start, richOccupation, playOccupation, playMinor, finishHarvest} = require("./support/verify-batch24.cjs");
const {BASE, loadSaveText} = require("./support/verify-batch2.cjs");
const card = "E026", setup = "E2E_SETUP_E026_SOW";
const owner = v => v.public.players[0];
const emptyFields = p => p.farm.flatMap((c,i) =>
  c.tile?.Field && c.tile.Field.crop == null && c.tile.Field.remaining===0 ? [i] : []);
const quiet = ["day_laborer","fishing","forest","clay_pit","grain_seeds","reed_bank","resource_market"];
const url = p=>new URL(p,BASE).href;

test("E026: legal round 7 and 9 sow-only of three fields, no bake, decline and replay", {
  timeout: 360000,
}, async t => {
  const ctx = await start(t,{players:2,cardIds:[card,setup],definitions:{
    [card]:{id:card,kind:"minor_improvement",cost:[["wood",1]],points:0,effects:[
      {WorkPhaseEndOfferSow:{max_plantings:4294967295,allow_bake:false,round_min:null,round_max:null,allowed_rounds:[7,9]}},
    ]},
    [setup]:richOccupation(setup,[],{food:30,grain:6,wood:10,clay:10,stone:10,reed:10}),
  }});
  const reset = seed=>ctx.api("/api/new",{players:2,seed,budget:1,card_set:ctx.deal.card_set});
  const play = (space,detail="None")=>ctx.api("/api/play",{space,detail});
  const save = async()=> (await ctx.api("/api/save",{})).save_text;
  async function getState(){
    const response=await ctx.page.request.get(url("/api/state"));
    assert.ok(response.ok(),await response.text());return response.json();
  }

  function prepared(v){
    const p=owner(v);
    return p.played_cards.includes(card)&&p.improvements.includes("fireplace2")&&
      emptyFields(p).length>=3&&p.supply.grain>=3;
  }

  async function reach(v,target,setupMode){
    for(let i=0;i<100;i++){
      if(v.decision){
        assert.equal(v.decision.type,"e026_sow");
        assert.equal(v.public.round,target);
        assert.ok(prepared(v),"three empty fields, three seeds, and an actual oven");
        return {view:v};
      }
      if(v.harvest){v=await finishHarvest(ctx.api,v);continue;}
      if(v.public.round>target||v.public.finished)return null;
      const p=owner(v);
      if(setupMode&&!p.played_cards.includes(setup)&&v.hand.includes(setup)&&v.legal.includes("lessons")){
        v=await playOccupation(ctx,setup);continue;
      }
      if(setupMode&&p.played_cards.includes(setup)&&!p.played_cards.includes(card)){
        const space=["meeting_place","major_improvement"].find(x=>v.legal.includes(x));
        if(space){v=await playMinor(ctx,card,space);continue;}
      }
      if(setupMode&&p.played_cards.includes(card)&&!p.improvements.includes("fireplace2")&&
         v.public.improvement_market.includes("fireplace2")&&v.legal.includes("major_improvement")){
        v=await play("major_improvement",{Buy:{improvement:"fireplace2",instant_bake:0}});continue;
      }
      if(setupMode&&p.played_cards.includes(card)&&emptyFields(p).length<3&&v.legal.includes("farmland")){
        const cell=p.farm.findIndex(c=>c.tile==="Empty");
        if(cell>=0){v=await play("farmland",{Plow:{cell}});continue;}
      }
      const space=quiet.find(x=>v.legal.includes(x));
      if(!space)return null;
      // Keep a canonical complete save before the real placement that opens
      // the round-end choice, so the exact same final work can be replayed.
      const raw=await save(), round=v.public.round, ready=prepared(v);
      v=await play(space);
      if(v.decision){
        assert.equal(v.decision.type,"e026_sow");
        assert.equal(v.public.round,target);
        if(!ready)return null;
        return {view:v,raw,space};
      }
      if(ready&&round===target&&v.harvest)
        assert.fail("prepared E026 owner lost the round-end sow offer");
    }
    return null;
  }

  let at=null;
  for(let seed=ctx.seed;seed<ctx.seed+60&&!at;seed++){
    const v=await reset(seed);
    if(!v.hand.includes(card)||!v.hand.includes(setup))continue;
    at=await reach(v,7,true);
  }
  assert.ok(at?.raw,"legal preparation reached the actual round 7 E026 offer");
  async function restore(at){
    const p=await loadSaveText(ctx,at.raw);
    assert.equal(p.public.round,at.view.public.round);
    return play(at.space);
  }
  async function settle(view,accept){
    const offer=view.decision;
    assert.equal(offer.type,"e026_sow");
    assert.equal(offer.player,0);
    assert.equal(offer.allow_bake,false);
    assert.deepEqual(offer.baking_sources,[]);
    assert.ok(offer.max_plantings>=3);
    const cells=emptyFields(owner(view)).slice(0,3);
    assert.equal(cells.length,3);
    assert.ok(cells.every(cell=>offer.planting_cells.includes(cell)));
    const before=await getState();
    const bad=await ctx.page.request.post(url("/api/decision"),{data:{
      decision_id:offer.decision_id,plantings:[],
      baking:[{improvement:"fireplace2",grain:1}],
    }});
    assert.equal(bad.ok(),false,"E026 cannot grant the independently legal Bake Bread action");
    assert.deepEqual(await getState(),before,"forged baking answer is atomic");
    await ctx.reload();
    let result;
    if(accept){
      await ctx.page.locator("#e026SowDecision").click();
      assert.equal(await ctx.page.locator("#baking").count(),0);
      assert.equal(await ctx.page.locator("#typedBakingFields").count(),0);
      await ctx.page.locator("#plants").fill(cells.map(c=>c+":小麦").join(","));
      result=await ctx.uiPost("/api/decision",()=>ctx.page.locator("#confirm").click());
    }else{
      result=await ctx.uiPost("/api/decision",()=>ctx.page.locator("#e026Decline").click());
    }
    assert.equal(result.ok,true,result.text);
    let end=result.view;
    assert.equal(end.harvest?.phase,"feeding");
    function verify(p){
      for(const cell of cells){
        const field=p.farm[cell].tile.Field;
        assert.equal(field.crop??null,accept?"grain":null);
        assert.equal(field.remaining,accept?2:0);
      }
    }
    verify(end.harvest.preview.players[0]);
    end=await finishHarvest(ctx.api,end);
    assert.equal(end.public.round,view.public.round+1);
    verify(owner(end));
    assert.equal(end.decision,null);
    const raw=await save();
    assert.deepEqual((await loadSaveText(ctx,raw)).public,end.public);
    assert.equal(await save(),raw);
    return end;
  }

  await settle(at.view,true);
  // From the identical legitimate pre-placement save, decline and leave
  // the fields empty through round 8 (no offer), then sow at round 9.
  const declined=await settle(await restore(at),false);
  const nine=await reach(declined,9,false);
  assert.ok(nine,"actual round 9 offer follows the round 7 decline");
  await settle(nine.view,true);
  assert.deepEqual(ctx.errors,[]);
});
