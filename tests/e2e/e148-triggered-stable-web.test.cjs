"use strict";
const assert=require("node:assert/strict");
const {test}=require("node:test");
const {start,playOccupation,finishHarvest}=require("./support/verify-batch24.cjs");
const {BASE,loadSaveText}=require("./support/verify-batch2.cjs");

const CARD="E148";
const owner=v=>v.public.players[0];
const sum=xs=>xs.reduce((a,b)=>a+b,0);
const left=v=>sum(v.public.work_quota)-sum(v.public.workers_placed);
const stableCells=p=>p.farm.flatMap((c,i)=>c.stable?[i]:[]);
const url=p=>new URL(p,BASE).href;
const quiet=["day_laborer","fishing","forest","clay_pit","reed_bank","grain_seeds",
  "copse","grove","hollow","traveling_players","resource_market","meeting_place"];
async function read(ctx){
  const response=await ctx.page.request.get(url("/api/state"));
  assert.ok(response.ok(),await response.text());return response.json();
}
async function save(ctx){return (await ctx.api("/api/save",{})).save_text;}
function workAfter(raw,offset){
  return JSON.parse(raw).game.log.events.slice(offset)
    .filter(e=>e.kind==="work"&&e.player!==0)
    .map(e=>({player:e.player,space:e.payload.Work.action.space}));
}
async function postUi(ctx,path,click){
  const [request,result]=await Promise.all([
    ctx.page.waitForRequest(r=>new URL(r.url()).pathname===path&&r.method()==="POST"),
    ctx.uiPost(path,click),
  ]);
  assert.equal(result.ok,true,result.text);
  return {view:result.view,payload:request.postDataJSON()};
}
async function reach(ctx,v,last){
  const round=last?4:1;
  for(let step=0;step<24;step++){
    if(v.decision||v.public.finished||v.public.round>round)return null;
    if(v.harvest){v=await finishHarvest(ctx.api,v);continue;}
    if(v.public.round===round&&v.public.active_player===0&&v.hand.includes(CARD)&&
       v.legal.includes("lessons")&&
       v.public.workers_placed[0]===Number(last)&&left(v)>1)return v;
    const space=quiet.find(x=>v.legal.includes(x));
    if(!space)return null;
    v=await ctx.api("/api/play",{space,detail:"None"});
  }
  return null;
}
function reserved(v){return owner(v).e148_reserved_spaces??[];}

for(const last of [false,true]){
  test("E148: controlled real 4p deal, mandatory free stable after rival "+
    (last?"harvest-final":"ordinary")+" placement and canonical replay", {timeout:360000},async t=>{
    const ctx=await start(t,{players:4,cardIds:[CARD]});
    const reset=seed=>ctx.api("/api/new",{players:4,seed,budget:1,card_set:ctx.deal.card_set});
    let scenario=null;
    for(let seed=ctx.seed;seed<ctx.seed+100&&!scenario;seed++){
      const initial=await reset(seed);
      if(!initial.hand.includes(CARD))continue;
      const ready=await reach(ctx,initial,last);
      if(!ready)continue;
      const raw=await save(ctx),offset=JSON.parse(raw).game.log.events.length;
      // Establish the rival's actual ordinary action without a reservation.
      // This counterfactual is not evidence of E148 firing; it selects a
      // deterministic legal opportunity, independent of whether E148 works.
      const played=await ctx.api("/api/play",{space:"lessons",detail:{PlayOccupation:{card_id:CARD}}});
      assert.equal(played.decision?.type,"e148_reserve_stables");
      const spaces=played.decision.candidate_spaces;
      let control=await ctx.api("/api/decision",{decision_id:played.decision.decision_id,e148_reserve_stables:[]});
      if(last&&!control.harvest)continue;
      if(control.harvest)control=await finishHarvest(ctx.api,control);
      if(control.decision)continue;
      const actions=workAfter(await save(ctx),offset);
      // Only the remaining workers of the current round count: automatic
      // CPU placements in the next round may already be in the canonical log.
      const currentActions=last?actions.slice(0,left(ready)-1):actions;
      if(last)assert.equal(currentActions.length,left(ready)-1);
      const target=last?currentActions.at(-1):currentActions.find(a=>spaces.includes(a.space));
      if(!target||!spaces.includes(target.space))continue;
      // The control did not reserve; the actual branch starts from the very
      // same canonical legal game and uses the normal occupation/choice UI.
      const before=await loadSaveText(ctx,raw);
      assert.deepEqual(before.public,ready.public);
      const v=await playOccupation(ctx,CARD);
      assert.equal(v.decision?.type,"e148_reserve_stables");
      const index=v.decision.candidate_spaces.indexOf(target.space);
      assert.ok(index>=0);
      assert.equal(v.decision.player,0);
      await ctx.page.locator("#e148Space_"+index).click();
      const placed=await postUi(ctx,"/api/decision",()=>ctx.page.locator("#e148Reserve").click());
      assert.deepEqual(placed.payload,{decision_id:v.decision.decision_id,e148_reserve_stables:[index]});
      let next=placed.view;
      if(!next.decision){
        // CPU may choose differently because a reservation exists. A true
        // matching rival use without an owner decision is a failure, not a
        // seed to skip silently.
        if(next.harvest)next=await finishHarvest(ctx.api,next);
        const actual=workAfter(await save(ctx),offset);
        assert.ok(!actual.some(a=>a.space===target.space),
          "a real rival used a reserved space without the mandatory owner choice");
        continue;
      }
      assert.equal(next.decision.type,"e148_place_triggered_reserved_stable");
      assert.equal(next.decision.source_card,CARD);
      assert.equal(next.decision.trigger_space,target.space);
      assert.equal(next.decision.player,0);
      const isFinal=typeof next.save_blocker==="string";
      if(isFinal!==last)continue;
      if(last)assert.equal(left(next),1,"last rival worker is staged before harvest");
      scenario={ready,view:next,offset,target}; 
    }
    assert.ok(scenario,"find an actual rival reservation trigger at the requested boundary");
    let {ready,view,offset,target}=scenario;
    const offer=view.decision;
    const cells=stableCells(owner(ready));
    const selected=offer.valid_sites.length-1,cell=offer.valid_sites[selected];
    assert.ok(offer.valid_sites.length>=2&&!cells.includes(cell));
    if(!last){
      assert.ok(!reserved(view).includes(target.space),"reservation is consumed before building");
      const pending=await save(ctx);
      const restored=await loadSaveText(ctx,pending);
      assert.deepEqual(restored.decision,offer);
      view=restored;
    }else{
      const response=await ctx.page.request.post(url("/api/save"),{data:{}});
      assert.equal(response.ok(),false,"final staged action is not yet saveable");
    }
    for(const bad of [
      {decision_id:offer.decision_id+1,site_index:selected},
      {decision_id:offer.decision_id,site_index:offer.valid_sites.length},
      {decision_id:offer.decision_id,site_index:null},
      {decision_id:offer.decision_id,cancel:true},
    ]){
      const old=await read(ctx);
      const response=await ctx.page.request.post(url("/api/decision"),{data:bad});
      assert.equal(response.ok(),false,"invalid/decline rejected");
      assert.deepEqual(await read(ctx),old,"rejection is atomic");
    }
    await ctx.reload();
    assert.equal(await ctx.page.locator("#actions").getByRole("button",{name:"辞退する",exact:true}).count(),0);
    const answer=await postUi(ctx,"/api/decision",()=>ctx.page.locator("#actions")
      .getByRole("button",{name:"マス"+cell+"に厩を建てる（無料）",exact:true}).click());
    assert.deepEqual(answer.payload,{decision_id:offer.decision_id,site_index:selected});
    let end=answer.view;
    const expected=[...cells,cell].sort((a,b)=>a-b);
    const check=p=>{
      assert.deepEqual(stableCells(p),expected);
      assert.equal(p.supply.wood,owner(ready).supply.wood,"no wood paid for the stable");
      assert.ok(!(p.e148_reserved_spaces??[]).includes(target.space));
    };
    if(last){
      assert.equal(end.harvest?.phase,"feeding");
      check(end.harvest.preview.players[0]);
      end=await finishHarvest(ctx.api,end);
      assert.equal(end.public.round,ready.public.round+1);
    }
    assert.equal(end.decision,null);
    check(owner(end));
    const raw=await save(ctx),actual=workAfter(raw,offset);
    const currentActions=last?actual.slice(0,left(ready)-1):actual;
    assert.ok(currentActions.some(a=>a.space===target.space&&a.player!==0),"canonical log records an actual rival trigger");
    if(last)assert.equal(currentActions.at(-1).space,target.space,"that rival placement was the final work of the harvest round");
    const loaded=await loadSaveText(ctx,raw);
    assert.deepEqual(loaded.public,end.public);
    assert.equal(await save(ctx),raw,"canonical replay and identical re-save");
    assert.deepEqual(ctx.errors,[]);
  });
}
