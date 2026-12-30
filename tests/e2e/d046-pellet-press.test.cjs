"use strict";
const assert=require("node:assert/strict");
const {test}=require("node:test");
const {chromium}=require("playwright-core");
const {BASE,advanceUntil,apiFor,dealWithCards,finishHarvestApi,idleAction,
  owner,playMinorWithUi,playOccupationWithUi,reload,setupOccupation,state,uiPost}=require("./support/card-batch1.cjs");
const id="D046",url=r=>new URL(r,BASE).href;
const actor=v=>(v.harvest?.preview??v.public).players[0];
const offers=v=>v.free_action_hints?.future_round_placements??[];
const option=v=>offers(v).findIndex(a=>a.CardAnytime?.card_id===id);
const deliveries=p=>Object.entries(p.round_space_deliveries??{}).flatMap(([round,entries])=>
  entries.filter(x=>x.card_id===id).flatMap(x=>{
    assert.equal(x.payload.good.good,"food");
    return Array(x.payload.good.amount).fill(Number(round));
  })).sort((a,b)=>a-b);
test("D046 Pellet Press: true once-per-round reed spend, overlapping food deliveries and R13 cap",{
  timeout:360000,
},async t=>{
  const chrome=process.env.AGRICOLA_CHROME_BIN;
  const browser=await chromium.launch({...(chrome?{executablePath:chrome}:{channel:"chrome"}),headless:true});
  t.after(()=>browser.close());
  const page=await browser.newPage({locale:"ja-JP",viewport:{width:1280,height:850}});
  const errors=[];page.on("pageerror",e=>errors.push(e.message));
  await page.goto(BASE);await page.waitForFunction(()=>!!state&&!busy);
  const api=apiFor(page),a="E2E_SETUP_D046_A",b="E2E_SETUP_D046_B";
  let view=(await dealWithCards(api,{players:2,cardIds:[id,a,b],overrides:{
    [a]:setupOccupation(a,{clay:2,reed:4,food:30}),[b]:setupOccupation(b,{})}})).view;
  const quiet=v=>idleAction(v,["day_laborer","fishing","meeting_place","traveling_players","reed_bank"]);
  async function reach(space){
    view=await advanceUntil(api,view,v=>!v.harvest&&!v.decision&&v.legal.includes(space),quiet);
  }
  for(const c of [a,b]){
    await reach("lessons");await reload(page);
    view=(await playOccupationWithUi(page,c)).view;view=await finishHarvestApi(api,view);
  }
  await reach("meeting_place");
  const clay=owner(view).supply.clay;
  await reload(page);view=(await playMinorWithUi(page,id)).view;
  assert.ok(actor(view).played_cards.includes(id));
  assert.equal(actor(view).supply.clay,clay-2);
  view=await finishHarvestApi(api,view);
  assert.deepEqual(deliveries(owner(view)),[]);
  const scheduled=[];
  function check(){
    assert.deepEqual(deliveries(owner(view)),scheduled.filter(r=>r>view.public.round).sort((a,b)=>a-b));
    assert.equal(view.public.players.slice(1).some(p=>deliveries(p).length),false);
  }
  async function replay(){
    const raw=(await api("/api/save",{})).save_text,saved=JSON.parse(raw);
    const response=await page.request.post(url("/api/load"),{headers:{"content-type":"application/json"},data:raw});
    assert.ok(response.ok(),await response.text());
    assert.deepEqual((await response.json()).public,view.public);
    const again=JSON.parse((await api("/api/save",{})).save_text);
    assert.deepEqual(again.game.public,saved.game.public);
    assert.equal(again.game.log.integrity_hash,saved.game.log.integrity_hash);
    await reload(page);assert.deepEqual((await state(page)).public,view.public);
    return raw;
  }
  async function pay(){
    const i=option(view);assert.ok(i>=0);
    const action=offers(view)[i],round=view.public.round,before={...owner(view).supply};
    const workers=view.public.workers_placed;
    await reload(page);await page.locator("#free").click();
    await page.locator("#freeKind").selectOption("future-round:"+i);
    const result=await uiPost(page,"/api/free",()=>page.locator("#confirm").click());
    assert.deepEqual(result.payload.action,action);
    view=result.view;
    assert.equal(owner(view).supply.reed,before.reed-1);
    assert.equal(owner(view).supply.food,before.food);
    assert.deepEqual(view.public.workers_placed,workers);
    for(let j=1;j<=4&&round+j<=14;j++)scheduled.push(round+j);
    check();assert.equal(option(view),-1);
    const raw=await replay();
    const refused=await page.request.post(url("/api/free"),{data:{action}});
    assert.ok(!refused.ok(),"same-round second payment rejected despite remaining reed");
    assert.equal((await api("/api/save",{})).save_text,raw);
  }
  async function next(){
    const round=view.public.round,food=owner(view).supply.food;
    const due=scheduled.filter(r=>r===round+1).length;
    let feed=0;
    for(let i=0;i<30&&view.public.round===round;i++){
      if(view.harvest){const p=view.harvest.preview.players[0];feed=p.family*2;assert.ok(p.supply.food>=feed);
        view=await finishHarvestApi(api,view);}
      else{const a=quiet(view);assert.ok(a);view=await api("/api/play",{space:a[0],detail:a[1]});}
    }
    assert.equal(view.public.round,round+1);assert.equal(owner(view).supply.food,food-feed+due);check();
  }
  view=await advanceUntil(api,view,v=>!v.harvest&&!v.decision&&option(v)>=0,quiet);
  assert.ok(view.public.round<=9);await pay();await next();await pay();
  let overlap=false;
  while(deliveries(owner(view)).length){
    const nextCount=scheduled.filter(r=>r===view.public.round+1).length;
    if(nextCount===2)overlap=true;await next();await replay();
  }
  assert.equal(overlap,true);
  view=await advanceUntil(api,view,v=>!v.harvest&&!v.decision&&v.public.round>=13&&option(v)>=0,
    v=>idleAction(v,["reed_bank"]));
  assert.equal(view.public.round,13);await pay();
  assert.deepEqual(deliveries(owner(view)),[14]);await replay();
  assert.deepEqual(errors,[]);
});
