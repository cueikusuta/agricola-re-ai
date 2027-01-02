"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  BASE, start, playOccupation, playMinor, loadSaveText, finishHarvestApi, idleAction,
} = require("./support/verify-batch2.cjs");
const {richOccupation} = require("./support/verify-batch25.cjs");

const CARD = "B087";
const SETUP = "E2E_SETUP_B087";
const B087 = {id:CARD,kind:"occupation",cost:[],points:0,
  effects:[{AfterWorkerDayLaborerBuildOrRenovate:{max_rooms:1}}]};
const defs = {
  B087,
  [SETUP]:richOccupation(SETUP),
  B145:{id:"B145",kind:"occupation",cost:[],points:0,effects:[
    {Prerequisite:{rule:{minimum_players:3}}},
    {Passive:{rule:"construction_reed_for_wood"}},
  ]},
  D081:{id:"D081",kind:"minor_improvement",cost:[["wood",1]],points:0,effects:[
    {Passive:{rule:{renovation_reed_discount:1}}},
    {AfterRenovationGain:{good:"stone",amount:1}},
  ]},
  A037:{id:"A037",kind:"minor_improvement",cost:[["wood",1]],points:0,effects:[
    {AfterRenovationOptionalExchange:{give:"wood",give_amount:1,receive:"grain",receive_amount:1,bonus_points:1}},
  ]},
  B016:{id:"B016",kind:"minor_improvement",cost:[["wood",1]],points:0,effects:[
    {OnPlayGain:{good:"food",amount:1}},
    {AfterRenovationBuildStable:{free_stables:1}},
  ]},
};
const owner = view => view.public.players[0];
const good = (p,g) => p.supply[g] ?? 0;
const rooms = p => p.farm.filter(x=>x.tile==="Room").length;
const stables = p => p.farm.filter(x=>x.stable).length;
const harvestRounds = [4,7,9,11,13,14];
const finalWorker = v => v.public.work_quota.reduce((a,b)=>a+b,0)
  - v.public.workers_placed.reduce((a,b)=>a+b,0)===1;
const ordinarySafe = ["fishing","grain_seeds","reed_bank","forest","clay_pit",
  "copse","grove","hollow","resource_market","traveling_players"];

async function dayLaborer(ctx){
  await ctx.reload();
  await ctx.openSpace("day_laborer");
  const played=await ctx.uiPost("/api/play",()=>ctx.page.locator("#confirm").click());
  assert.equal(played.ok,true,played.text);
  assert.equal(played.view.decision?.type,"b087_build_or_renovate");
  return played.view;
}
function selector(option){
  if(option.choice==="none")return "#b087Decline";
  return "#b087_"+option.choice+"_"+(option.site??"renovate")+"_"+(option.payment||"ordinary");
}
async function choose(ctx,option){
  await ctx.reload();
  const result=await ctx.uiPost("/api/decision",()=>ctx.page.locator(selector(option)).click());
  assert.equal(result.ok,true,result.text);
  return result.view;
}
async function canonical(ctx,view){
  const saved=(await ctx.api("/api/save",{})).save_text;
  const replay=await loadSaveText(ctx,saved);
  assert.deepEqual(replay.public,view.public);
  assert.equal((await ctx.api("/api/save",{})).save_text,saved);
}

test("B087: actual Day Laborer owner choices, ordinary and B145 substitute payment, decline and replay",{
  timeout:300000,
},async t=>{
  const ctx=await start(t,{players:3,cardIds:[SETUP,"B145",CARD],definitions:defs});
  let v=ctx.view;
  const needed=[SETUP,"B145",CARD];
  for(let step=0;step<100;step++){
    if(needed.every(id=>owner(v).played_cards.includes(id))
        && v.legal.includes("day_laborer") && v.public.workers_placed[0]+1<v.public.work_quota[0] && !v.harvest && !v.decision)break;
    if(v.harvest){v=await finishHarvestApi(ctx.api,v);continue;}
    if(v.decision){assert.equal(v.decision.type,"b087_build_or_renovate");v=await ctx.api("/api/decision",{decision_id:v.decision.decision_id,choice:"none"});continue;}
    const next=needed.find(id=>!owner(v).played_cards.includes(id));
    const lesson=["lessons","extra_lessons"].find(id=>v.legal.includes(id));
    if(next && lesson){v=await playOccupation(ctx,next,lesson);continue;}
    const space=ordinarySafe.find(id=>v.legal.includes(id));
    assert.ok(space,"legal ordinary preparation");
    v=await ctx.api("/api/play",{space,detail:"None"});
  }
  assert.ok(needed.every(id=>owner(v).played_cards.includes(id)));
  assert.ok(v.legal.includes("day_laborer")&&v.public.workers_placed[0]+1<v.public.work_quota[0]);
  const before=owner(v);
  const offerView=await dayLaborer(ctx), offer=offerView.decision;
  const site=offer.options.find(o=>o.choice==="build_room"&&o.payment==="ordinary"&&
    offer.options.some(p=>p.choice==="build_room"&&p.site===o.site&&p.payment==="wood"))?.site;
  assert.ok(Number.isInteger(site),"same genuine site supports both payments");
  for(const payment of ["ordinary","wood"])
    assert.ok(offer.options.some(o=>o.choice==="renovate"&&o.payment===payment));
  const raw=(await ctx.api("/api/save",{})).save_text;
  for(const bad of [
    {decision_id:offer.decision_id+1,choice:"none"},
    {decision_id:offer.decision_id,choice:"build_room",site:99,payment:"ordinary"},
    {decision_id:offer.decision_id,choice:"build_room",site,payment:"frame_builder"},
  ]){
    const response=await ctx.page.request.post(new URL("/api/decision",BASE).href,{data:bad});
    assert.equal(response.ok(),false);
    assert.equal((await ctx.api("/api/save",{})).save_text,raw);
  }
  for(const option of [
    {choice:"none"},
    ...offer.options.filter(o=>(o.choice==="build_room"&&o.site===site)||o.choice==="renovate"),
  ]){
    const restored=await loadSaveText(ctx,raw);
    assert.deepEqual(restored.decision,offer);
    const after=await choose(ctx,option), p=owner(after);
    assert.equal(after.decision,null);
    const wood=option.payment==="wood", build=option.choice==="build_room", renov=option.choice==="renovate";
    assert.equal(rooms(p),rooms(before)+Number(build));
    assert.equal(p.house,renov?"clay":"wood");
    assert.equal(good(p,"wood"),good(before,"wood")-(build?5+Number(wood):renov?Number(wood):0));
    assert.equal(good(p,"reed"),good(before,"reed")-(wood?0:build?2:renov?1:0));
    assert.equal(good(p,"clay"),good(before,"clay")-(renov?rooms(before):0));
    if(build)assert.equal(p.farm[site].tile,"Room");
    assert.equal(after.public.workers_placed[0],v.public.workers_placed[0]+1);
    assert.ok(after.public.used.includes("day_laborer"));
    await canonical(ctx,after);
  }
  assert.deepEqual(ctx.errors,[]);
});

async function controlledDeal(ctx,seed,names){
  const base=ctx.deal.card_set;
  const initial=await ctx.api("/api/new",{players:3,seed,budget:1,card_set:base});
  const swap=new Map();
  for(const kind of ["occupation","minor_improvement"]){
    const missing=names.filter(id=>!initial.hand.includes(id)&&base.definitions.find(x=>x.id===id)?.kind===kind);
    const fillers=initial.hand.filter(id=>!names.includes(id)&&base.definitions.find(x=>x.id===id)?.kind===kind);
    if(fillers.length<missing.length)return null;
    missing.forEach((id,i)=>{
      swap.set(id,base.definitions.find(x=>x.id===fillers[i]));
      swap.set(fillers[i],base.definitions.find(x=>x.id===id));
    });
  }
  const card_set={definitions:base.definitions.map(x=>swap.get(x.id)??x)};
  const view=await ctx.api("/api/new",{players:3,seed,budget:1,card_set});
  return names.every(id=>view.hand.includes(id))?view:null;
}

async function reachFinal(ctx,seed,names){
  let v=await controlledDeal(ctx,seed,names);
  if(!v)return null;
  for(let step=0;step<100;step++){
    const p=owner(v), all=names.every(id=>p.played_cards.includes(id));
    if(all && p.house==="wood" && good(p,"clay")>=rooms(p) && good(p,"wood")>=1 &&
       harvestRounds.includes(v.public.round) && finalWorker(v) && v.legal.includes("day_laborer") &&
       !v.decision && !v.harvest)return v;
    if(v.public.finished||v.public.round>13)return null;
    if(v.harvest){v=await finishHarvestApi(ctx.api,v);continue;}
    if(v.decision){
      if(v.decision.type!=="b087_build_or_renovate")return null;
      v=await ctx.api("/api/decision",{decision_id:v.decision.decision_id,choice:"none"});
      continue;
    }
    const lessons=["lessons","extra_lessons"].find(id=>v.legal.includes(id));
    const occ=[SETUP,CARD].find(id=>!p.played_cards.includes(id));
    if(occ&&lessons){
      v=await ctx.api("/api/play",{space:lessons,detail:{PlayOccupation:{card_id:occ}}});continue;
    }
    const minor=["D081","A037","B016"].find(id=>!p.played_cards.includes(id));
    if(minor&&v.legal.includes("meeting_place")&&good(p,"wood")>=1){
      v=await ctx.api("/api/play",{space:"meeting_place",detail:{PlayMinor:{card_id:minor}}});continue;
    }
    // If all the minors are played, grow a third worker through an actual
    // room and family-growth action to obtain the real final-worker timing.
    if(!minor&&rooms(p)===2&&v.legal.includes("farm_expansion")&&good(p,"wood")>=5&&good(p,"reed")>=2){
      const site=v.detail_hints?.farm_expansion?.room_cells?.[0];
      if(site!==undefined){
        v=await ctx.api("/api/play",{space:"farm_expansion",detail:{Build:{rooms:[site],stables:[]}}});continue;
      }
    }
    if(rooms(p)>p.family&&v.legal.includes("family_growth_with_room")){
      v=await ctx.api("/api/play",{space:"family_growth_with_room",detail:"None"});continue;
    }
    const priority=(good(p,"clay")<rooms(p)?["clay_pit","hollow"]:[])
      .concat(good(p,"wood")<1?["forest","grove","copse"]:[])
      .concat(good(p,"food")<8?["fishing","traveling_players"]:[])
      .concat(ordinarySafe);
    const space=priority.find(id=>v.legal.includes(id))??(v.legal.includes("day_laborer")?"day_laborer":null);
    if(!space)return null;
    v=await ctx.api("/api/play",{space,detail:"None"});
  }
  return null;
}

test("B087: actual final human Day Laborer nested renovation before manual harvest and replay",{
  timeout:300000,
},async t=>{
  const names=[SETUP,CARD,"D081","A037","B016"];
  const ctx=await start(t,{players:3,cardIds:names,definitions:defs});
  let v=null,seed=null;
  for(const candidate of [...new Set([ctx.seed,...Array.from({length:36},(_,i)=>i+1)])]){
    const reached=await reachFinal(ctx,candidate,names);
    if(reached){v=reached;seed=candidate;break;}
  }
  assert.ok(v,"real dealt game reaches a funded final human worker with all four effect cards");
  t.diagnostic("B087 final seed="+seed+" round="+v.public.round+" quota="+v.public.work_quota.join("/"));
  const pre=owner(v), round=v.public.round, workers=v.public.workers_placed[0];
  assert.ok(finalWorker(v));
  const raw=(await ctx.api("/api/save",{})).save_text;
  let expected;
  for(let attempt=0;attempt<2;attempt++){
    const restored=await loadSaveText(ctx,raw);
    assert.deepEqual(restored.public,v.public);
    const offerView=await dayLaborer(ctx);
    assert.ok(offerView.decision.options.some(o=>o.choice==="renovate"&&o.payment==="ordinary"));
    let current=await choose(ctx,{choice:"renovate",payment:"ordinary"});
    let orders=0,exchanges=0,stableChoices=0;
    for(let i=0;i<8&&current.harvest?.phase!=="feeding";i++){
      const d=current.decision;
      assert.ok(d,"nested renovation decision before feeding");
      assert.equal(current.public.round,round);
      assert.equal(current.public.workers_placed[0],workers);
      await ctx.reload();
      let posted;
      if(d.type==="e013_trigger_order"){
        const button=ctx.page.locator("#actions button").filter({hasText:/から$/}).first();
        for(let k=0;k<d.cards.length-2;k++)await button.click();
        posted=await ctx.uiPost("/api/decision",()=>button.click());orders++;
      }else if(d.type==="a037_renovation_exchange"){
        posted=await ctx.uiPost("/api/decision",()=>ctx.page.locator("#actions").getByRole("button",{name:"交換する",exact:true}).click());exchanges++;
      }else if(d.type==="e013_renovation_stable"){
        posted=await ctx.uiPost("/api/decision",()=>ctx.page.locator("#actions").getByRole("button",{name:"マス"+d.cells[0]+"に厩を建てる",exact:true}).click());stableChoices++;
      }else assert.fail("unexpected nested "+d.type);
      assert.equal(posted.ok,true,posted.text);
      current=posted.view;
    }
    assert.deepEqual([orders,exchanges,stableChoices],[1,1,1]);
    assert.equal(current.harvest?.phase,"feeding");
    assert.equal(current.public.round,round);
    const projected=current.harvest.preview.players[0];
    assert.deepEqual(current.harvest.preview.workers_placed,current.harvest.preview.work_quota);
    assert.equal(projected.house,"clay");
    assert.equal(good(projected,"stone"),good(pre,"stone")+1);
    assert.equal(good(projected,"grain"),good(pre,"grain")+1);
    assert.equal(good(projected,"wood"),good(pre,"wood")-1);
    assert.equal(projected.bonus_points??0,(pre.bonus_points??0)+1);
    assert.equal(stables(projected),stables(pre)+1);
    // Actual manual two-phase harvest; staged mid-sequence Web saves are
    // intentionally blocked, so the full prior turn is replayed instead.
    const fed=await ctx.api("/api/harvest",{feeding:{priorities:["stored_food","joinery","pottery","basketry","vegetables","grain","sheep","boar","cattle"],preserve_pairs_first:true,extra_crafting:[]}});
    assert.equal(fed.harvest?.phase,"breeding");
    current=await finishHarvestApi(ctx.api,fed);
    assert.equal(current.public.round,round+1);
    assert.equal(current.public.workers_placed[0],0);
    assert.equal(owner(current).house,"clay");
    assert.equal(good(owner(current),"stone"),good(projected,"stone"));
    assert.equal(owner(current).bonus_points,projected.bonus_points);
    assert.equal(stables(owner(current)),stables(projected));
    await canonical(ctx,current);
    if(expected)assert.deepEqual(current.public,expected);
    expected=current.public;
  }
  assert.deepEqual(ctx.errors,[]);
});
