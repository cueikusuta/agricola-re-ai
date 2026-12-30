"use strict";
const assert=require("node:assert/strict");
const {test}=require("node:test");
const {chromium}=require("playwright-core");
const {BASE,advanceUntil,apiFor,dealWithCards,finishHarvestApi,idleAction,
 owner,openSpace,playOccupationWithUi,reload,setupOccupation,state,uiPost}=require("./support/card-batch1.cjs");
const id="D154",setup="E2E_SETUP_D154",url=r=>new URL(r,BASE).href;
const actor=v=>(v.harvest?.preview??v.public).players[0];
test("D154 Chimney Sweep: actual stone renovation with zero stone, end-game other-house scoring and replay",{
  timeout:360000,
},async t=>{
  const chrome=process.env.AGRICOLA_CHROME_BIN;
  const browser=await chromium.launch({...(chrome?{executablePath:chrome}:{channel:"chrome"}),headless:true});
  t.after(()=>browser.close());
  const page=await browser.newPage({locale:"ja-JP",viewport:{width:1280,height:850}});
  const errors=[];page.on("pageerror",e=>errors.push(e.message));
  await page.goto(BASE);await page.waitForFunction(()=>!!state&&!busy);
  const api=apiFor(page);
  const support=setupOccupation(setup,{clay:4,reed:3,food:30});
  let view=(await dealWithCards(api,{players:4,cardIds:[id,setup],overrides:{[setup]:support}})).view;
  const quiet=v=>idleAction(v,["western_quarry","eastern_quarry","resource_market"]);
  async function reach(space,minRound=1){
    view=await advanceUntil(api,view,v=>!v.harvest&&!v.decision&&v.public.round>=minRound&&v.legal.includes(space),quiet);
  }
  for(const card of [setup,id]){
    await reach("lessons");await reload(page);
    view=(await playOccupationWithUi(page,card)).view;view=await finishHarvestApi(api,view);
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
  }
  function score(){
    const others=view.public.players.slice(1).filter(p=>p.house==="stone").length;
    assert.equal(view.standings.scores[0].categories.card_bonus,others,
      "the owner never scores their own stone house");
  }
  let round=0;
  for(const material of ["clay","stone"]){
    await reach("house_redevelopment",round+1);round=view.public.round;
    const before={...owner(view).supply};
    assert.equal(before.stone,0,"normal two-stone renovation cannot be paid before D154 discount");
    await reload(page);await openSpace(page,"house_redevelopment");
    await page.locator("#buy").selectOption("");
    const result=await uiPost(page,"/api/play",()=>page.locator("#confirm").click());
    const p=actor(result.view);assert.equal(p.house,material);
    assert.equal(p.supply.reed,before.reed-1);
    assert.equal(p.supply.clay,before.clay-(material==="clay"?2:0));
    assert.equal(p.supply.stone,0);
    view=await finishHarvestApi(api,result.view);
    await replay();score();
  }
  for(let i=0;i<160&&!view.public.finished;i++){
    if(view.harvest){view=await finishHarvestApi(api,view);continue;}
    const a=idleAction(view);assert.ok(a);
    view=await api("/api/play",{space:a[0],detail:a[1]});
  }
  assert.equal(view.public.finished,true);assert.equal(owner(view).house,"stone");
  score();const final=view.standings;await replay();assert.deepEqual(view.standings,final);score();
  assert.deepEqual(errors,[]);
});
