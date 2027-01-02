"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {openBrowser, client} = require("./optional-choice-helpers.cjs");

// Pool held independently of the controlled-deal owner choice regression.
// This test preserves ordinary deal exclusion across 2/3/4 players.
test("B135: Nutrition Expert is held out of the Web implemented deal pool for 2/3/4 players", {
  timeout: 120000,
}, async t => {
  const {page} = await openBrowser(t);
  const ui = client(page);
  for (const players of [2, 3, 4]) {
    const view = await ui.api("/api/new", {players, seed: 1, budget: 1, preset: "implemented"});
    const ids = view.card_definitions.map(card => card.id);
    assert.ok(!ids.includes("B135"), `B135 stays held out of the ${players}-player implemented pool`);
  }
});

const {start, playOccupation, loadSaveText, finishHarvestApi, idleAction} =
  require("./support/verify-batch2.cjs");
const {openHand, richOccupation} = require("./support/verify-batch25.cjs");
const B135 = {
  id: "B135", kind: "occupation", cost: [], points: 0,
  effects: [
    {Prerequisite: {rule: {minimum_players: 3}}},
    {StartRoundExchangeForFoodAndPoints: {
      give_animal: true, give_grain: 1, give_vegetable: 1, receive_food: 5, receive_points: 2,
    }},
  ],
};
const owner = v => v.public.players[0];
function count(v, animal) {
  const p = owner(v);
  return Number(p.pet === animal) +
    p.pastures.filter(x => x.animal === animal).reduce((n,x)=>n+x.quantity,0) +
    p.farm.filter(x => x.stable_animal === animal).reduce((n,x)=>n+1+(x.stable_extra || 0),0);
}

test("B135: normal three-player opening exchange, owner chooses livestock, decline and canonical replay", {
  timeout: 300000,
}, async t => {
  const setup = "E2E_SETUP_B135";
  const ctx = await start(t, {players:3, cardIds:["B135",setup],
    definitions:{B135,[setup]:richOccupation(setup)}});
  const {api,errors} = ctx;
  let v = await openHand(ctx, setup, "B135");
  v = await playOccupation(ctx,"B135");
  assert.ok(owner(v).played_cards.includes("B135"));
  assert.equal(owner(v).bonus_points ?? 0,0);
  const playedRound=v.public.round;
  // Legal ordinary board actions only: acquire one sheep (pet) and
  // a separate boar in a pasture. Decline intermediate, payable offers.
  let sawMissing = false;
  for(let i=0;i<100;i++){
    if(v.decision?.source_card === "B135"){
      if(v.decision.animals.length >= 2) break;
      v=await api("/api/decision",{decision_id:v.decision.decision_id,decline:true});
      continue;
    }
    assert.equal(v.decision,null,"unexpected setup decision");
    if(v.harvest){v=await finishHarvestApi(api,v);continue;}
    assert.equal(v.public.finished,false);
    if(v.public.workers_placed[0]===0 && v.public.round>playedRound &&
       count(v,"sheep")+count(v,"boar")+count(v,"cattle")===0) sawMissing=true;
    const p=owner(v);
    if(p.pastures.length===0 && v.legal.includes("fencing") && p.supply.wood>=4){
      v=await api("/api/play",{space:"fencing",detail:{Fence:{pastures:[[6]]}}});
      continue;
    }
    if(sawMissing && count(v,"sheep")===0 && p.pet==null && v.legal.includes("sheep_market")){
      const pile=v.public.animal_accumulations.sheep_market;
      if(pile>0){
        v=await api("/api/play",{space:"sheep_market",detail:{Animals:{
          animal:"sheep",to_pastures:[],to_stables:[],pet:true,discard:pile-1,cook:0,to_cards:[],
        }}});
        continue;
      }
    }
    if(count(v,"boar")===0 && p.pastures.length>0 && v.legal.includes("pig_market")){
      const pile=v.public.animal_accumulations.pig_market;
      if(pile>0){
        v=await api("/api/play",{space:"pig_market",detail:{Animals:{
          animal:"boar",to_pastures:[[p.pastures[0].id,1]],to_stables:[],pet:false,discard:pile-1,cook:0,to_cards:[],
        }}});
        continue;
      }
    }
    const move=idleAction(v,["sheep_market","pig_market","cattle_market"]);
    assert.ok(move,"legal ordinary progression");
    v=await api("/api/play",{space:move[0],detail:move[1]});
  }
  assert.ok(sawMissing,"no offer before any livestock is held");
  assert.equal(v.decision?.type,"b135_nutrition_expert","real round-opening choice");
  const offer=v.decision;
  assert.equal(offer.player,0);
  assert.deepEqual(offer.animals,["sheep","boar"]);
  assert.equal(v.public.workers_placed[0],0);
  const raw=(await api("/api/save",{})).save_text;
  const before=owner(v);
  const invalid=await ctx.page.request.post(new URL("/api/decision",ctx.page.url()).href,{
    data:{decision_id:offer.decision_id,option_index:2},
  });
  assert.equal(invalid.ok(),false);
  assert.equal((await api("/api/save",{})).save_text,raw);
  for(const index of [null,0,1]){
    const restored=await loadSaveText(ctx,raw);
    assert.deepEqual(restored.decision,offer);
    const answer=await ctx.uiPost("/api/decision",()=>ctx.page.locator(
      index===null?"#b135Decline":"#b135Choice_"+index).click());
    assert.equal(answer.ok,true,answer.text);
    const after=answer.view;
    assert.equal(after.decision?.source_card === "B135",false);
    const gain=index===null?0:1;
    assert.equal(owner(after).supply.grain,before.supply.grain-gain);
    assert.equal(owner(after).supply.vegetable,before.supply.vegetable-gain);
    assert.equal(owner(after).supply.food,before.supply.food+5*gain);
    assert.equal(owner(after).bonus_points ?? 0,(before.bonus_points ?? 0)+2*gain);
    for(const [i,animal] of offer.animals.entries()){
      assert.equal(count(after,animal),count(v,animal)-Number(index===i));
    }
    assert.equal(after.public.workers_placed[0],0);
    const saved=(await api("/api/save",{})).save_text;
    const replay=await loadSaveText(ctx,saved);
    assert.deepEqual(replay.public,after.public);
    assert.equal((await api("/api/save",{})).save_text,saved);
    if(index!==null){
      // Keep the serialized u64 seed/hash/event values byte-exact: parsing
      // and stringifying through JavaScript rounds larger integers.
      const bonus=/"bonus_points"\s*:\s*2\b/g;
      assert.equal([...saved.matchAll(bonus)].length,1,"only the owner has this bonus");
      const forged=saved.replace(bonus,match=>match.replace(/2$/,"4"));
      assert.equal(JSON.parse(forged).game.public.players[0].bonus_points,4);
      const response=await ctx.page.request.post(new URL("/api/load",ctx.page.url()).href,{
        headers:{"content-type":"application/json"},data:forged,
      });
      assert.equal(response.ok(),false,"unaltered hash/log cannot authorize altered B135 bonus");
      assert.match(await response.text(),/bonus points/);
      assert.equal((await api("/api/save",{})).save_text,saved,"tampered load is atomic");
    }
  }
  assert.deepEqual(errors,[]);
});
