"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {openBrowser, client} = require("./optional-choice-helpers.cjs");

// Pool-held: A132 Publican is implemented in the engine (implementation_status
// "tested") but is intentionally excluded from every deal pool by the shared
// CardPool rules, not by a Web-specific defect.
// CardPool excludes OtherPlayerInterruptCard kinds outside the live-dispatch allowlist (src/registry.rs).
// The supplemental-deal Chromium test below does not release that protection.
// This test pins the pool-held state across all printed player counts.
test("A132: Publican is held out of the Web implemented deal pool for 2/3/4 players", {
  timeout: 120000,
}, async t => {
  const {page} = await openBrowser(t);
  const ui = client(page);
  for (const players of [2, 3, 4]) {
    const view = await ui.api("/api/new", {players, seed: 1, budget: 1, preset: "implemented"});
    const ids = view.card_definitions.map(card => card.id);
    assert.ok(!ids.includes("A132"), `A132 stays held out of the ${players}-player implemented pool`);
  }
});


const {BASE, finishHarvest, loadSaveText, playOccupation} = require("./support/verify-batch7.cjs");
const A132 = {id:"A132", kind:"occupation", cost:[], points:0,
  effects:[{OtherPlayerInterruptCard:{kind:"a132_tavern_keeper"}}]};
const locked = {Prerequisite:{rule:{minimum_round:14}}};
const countFields = p => p.farm.filter(c => c.tile?.Field).length;
const ordinary = ["clay_pit","hollow","reed_bank","forest","copse","grove",
  "resource_market","day_laborer","fishing","traveling_players","western_quarry","eastern_quarry"];

test("A132: actual rival Drill Harrow before-sow continuation renders owner choice, both answers and native replay", {
  timeout:360000,
}, async t => {
  const {page,errors} = await openBrowser(t,{deferLoad:true});
  const ctx = {page,errors,...client(page)};
  const {api} = ctx;
  const baseline = await api("/api/new",{players:4,seed:1,budget:1,preset:"implemented"});
  assert.ok(!baseline.card_definitions.some(c=>c.id==="A132"));
  const d017 = baseline.card_definitions.find(c=>c.id==="D017");
  assert.ok(d017,"D017 is the real implemented Drill Harrow definition");
  // The rival's Lessons occupation grants a normal improvement purchase
  // after gaining resources. D017 still costs wood and is the only unlocked
  // minor. Keep the owner's preparation resource-only.
  const prep = Array.from({length:8},(_,i)=>({
    id:"A132_PREP_"+i,kind:"occupation",cost:[],points:0,effects:[
      {OnPlayGain:{good:"food",amount:30}},
      {OnPlayGain:{good:"grain",amount:3}},
      {OnPlayGain:{good:"wood",amount:2}},
      ...(i<4?["OnPlayRunFieldPhaseThenGrantMajorOrMinorImprovement"]:[]),
    ],
  }));
  const card_set = {definitions:[A132,d017,...prep,
    ...Array.from({length:19},(_,i)=>({id:"A132_OCC_"+i,kind:"occupation",cost:[],points:0,effects:[locked]})),
    ...Array.from({length:27},(_,i)=>({id:"A132_MINOR_"+i,kind:"minor_improvement",cost:[],points:0,effects:[locked]})),
  ]};
  let found, dealt=0, played=0, offers=0, prefixOffers=0;
  let scannedSeeds=0;
  const scanStart=Date.now();
  const samples=[];
  // Seed 37 is the known good deal; the full 1..160 scan stays as the fallback.
  const seedOrder=[...new Set([37,...Array.from({length:160},(_,i)=>i+1)])];
  for(const seed of seedOrder){
    if(found) break;
    scannedSeeds++;
    let view=await api("/api/new",{players:4,seed,budget:1,card_set});
    if(!view.hand.includes("A132")||view.hand.includes("D017")) continue;
    const start=JSON.parse((await api("/api/save",{})).save_text);
    const actor=start.game.cards.hands.findIndex(hand=>hand.includes("D017"));
    if(actor<=0||!start.game.cards.hands[actor].some(id=>/^A132_PREP_[0-3]$/.test(id))) continue;
    dealt++;
    let didPlay=false;
    for(let step=0;step<32&&!found;step++){
      if(view.decision){
        assert.equal(view.decision.type,"a132_publican","only the real Publican choice is expected");
        offers++;
        if(view.decision.actor===actor && view.public.players[actor].played_cards.includes("D017") &&
          view.public.workers_placed[0]<view.public.players[0].family &&
          !view.harvest){
          const response=await page.request.post(new URL("/api/save",BASE).href,{data:{}});
          if(response.ok()){
            const saved=(await response.json()).save_text;
            const game=JSON.parse(saved).game;
            const events=game.log.events;
            const work=events.findLastIndex(e=>e.kind==="work"&&e.player===actor &&
              ["grain_utilization","cultivation"].includes(e.payload?.Work?.action?.space));
            const tail=work<0?[]:events.slice(work+1);
            const prefix=tail.find(e=>e.kind==="pending_resolution"&&e.player===actor&&
              e.payload?.PendingResolution?.from_resume===true&&
              e.payload.PendingResolution.resolution?.kind==="plow_fields"&&
              e.payload.PendingResolution.resolution.site_indices?.length===1);
            const action=game.pending?.continuation?.completion?.action;
            const sow=action?.detail?.Sow??action?.detail?.SowDetailed;
            if(prefix && game.pending?.continuation?.kind==="before_work" &&
              sow?.plantings?.some(p=>p.crop==="grain"&&!p.extra) &&
              !(sow.bake>0) && !(sow.baking?.length>0)){
              prefixOffers++;
              found={seed,actor,view,saved,game,work,prefix};
              break;
            }
            if(samples.length<6) samples.push({seed,actor,round:view.public.round,
              work,tail:tail.map(e=>[e.kind,e.player,e.payload?.PendingResolution?.resolution?.kind]),
              pending:game.pending?.continuation?.kind});
          }
        }
        view=await api("/api/decision",{decision_id:view.decision.decision_id,accept:false});
        continue;
      }
      if(view.harvest){view=await finishHarvest(api,view);continue;}
      if(view.public.finished||view.public.round>10) break;
      const owner=view.public.players[0];
      if(!didPlay&&view.public.players[actor].played_cards.includes("D017")){played++;didPlay=true;}
      const lesson=["lessons","extra_lessons"].find(id=>view.legal.includes(id));
      if(!owner.played_cards.includes("A132")&&lesson){
        view=await playOccupation(ctx,"A132",lesson);
        continue;
      }
      const prepCard=view.hand.find(id=>/^A132_PREP_[4-7]$/.test(id));
      if(lesson&&prepCard&&(owner.supply.grain===0||owner.supply.food<4)){
        view=await api("/api/play",{space:lesson,detail:{PlayOccupation:{card_id:prepCard}}});
        continue;
      }
      const space=owner.supply.grain===0&&view.legal.includes("grain_seeds")?"grain_seeds":
        ordinary.find(id=>view.legal.includes(id));
      if(!space) break;
      view=await api("/api/play",{space,detail:"None"});
    }
  }
  t.diagnostic(`A132 scan: hitSeed=${found?.seed} scannedSeeds=${scannedSeeds} dealt=${dealt} played=${played} offers=${offers} elapsedMs=${Date.now()-scanStart}`);
  assert.ok(found,"no real D017 -> A132 non-final owner offer: "+JSON.stringify({dealt,played,offers,prefixOffers,samples}));
  const {seed,actor,view,saved,game,work,prefix}=found;
  const offer=view.decision;
  t.diagnostic("actual D017 -> A132 seed="+seed+" R"+view.public.round+" actor="+actor);
  assert.equal(offer.type,"a132_publican");
  assert.equal(offer.grain,1);
  assert.equal(offer.bonus_points,1);
  assert.equal(game.pending.player,0);
  assert.equal(game.pending.continuation.player,actor);
  assert.equal(game.public.active_player,actor);
  assert.equal(prefix.player,actor);
  const ownerBefore=view.public.players[0], actorBefore=view.public.players[actor];
  assert.ok(ownerBefore.played_cards.includes("A132"));
  assert.ok(actorBefore.played_cards.includes("D017"));
  assert.ok(ownerBefore.supply.grain>=1);
  const fieldsBefore=countFields(actorBefore);
  const plantedBefore=actorBefore.farm.filter(c=>c.tile?.Field?.crop!=null).length;
  const plantedAction=game.pending.continuation.completion.action;
  assert.equal(plantedAction.space,game.log.events[work].payload.Work.action.space);
  const planting=plantedAction.detail?.Sow?.plantings??plantedAction.detail?.SowDetailed?.plantings;
  assert.ok(planting?.length>0,"the actual rival action must sow crops, not merely bake");
  const grainSeeds=planting.filter(p=>p.crop==="grain"&&!p.extra).length;
  assert.ok(grainSeeds>0,"a genuine grain planting is needed to inspect the gift before seed spend");
  for(const accept of [false,true]){
    const restored=await loadSaveText(ctx,saved);
    assert.deepEqual(restored.public,view.public);
    assert.deepEqual(restored.decision,offer);
    assert.match(await page.locator("#notice").textContent(),/居酒屋の店主/);
    assert.equal(await page.locator("#a132Choice_true").count(),1);
    assert.equal(await page.locator("#a132Choice_false").count(),1);
    for(const invalid of [{decision_id:offer.decision_id+1,accept:true},
      {decision_id:offer.decision_id,accept:true,actor:0}]){
      const response=await page.request.post(new URL("/api/decision",BASE).href,{data:invalid});
      assert.equal(response.ok(),false);
      assert.equal((await api("/api/save",{})).save_text,saved);
    }
    const answer=await ctx.uiPost("/api/decision",()=>page.locator("#a132Choice_"+accept).click());
    assert.equal(answer.ok,true,answer.text);
    const after=answer.view;
    assert.equal(after.public.round,view.public.round);
    assert.equal(after.public.active_player,0);
    assert.equal(after.harvest,null);
    assert.equal(after.decision,null);
    assert.equal(after.public.players[0].supply.grain,ownerBefore.supply.grain-Number(accept));
    assert.equal(after.public.players[0].bonus_points ?? 0,(ownerBefore.bonus_points ?? 0)+Number(accept));
    const rival=after.public.players[actor];
    assert.equal(rival.supply.grain,actorBefore.supply.grain+Number(accept)-grainSeeds);
    assert.equal(rival.supply.food,actorBefore.supply.food,"D017 is not charged a second time");
    assert.equal(countFields(rival),fieldsBefore,"D017 adds no duplicate field on resume");
    assert.equal(rival.farm.filter(c=>c.tile?.Field?.crop!=null).length,plantedBefore+planting.length);
    assert.equal(after.public.workers_placed[actor],view.public.workers_placed[actor]+1);
    const committed=(await api("/api/save",{})).save_text;
    const replayed=await loadSaveText(ctx,committed);
    assert.deepEqual(replayed.public,after.public);
    assert.equal((await api("/api/save",{})).save_text,committed);
  }
  assert.deepEqual(errors,[]);
});
