"use strict";
const assert=require("node:assert/strict");
const {test}=require("node:test");
const {chromium}=require("playwright-core");
const {BASE,advanceUntil,apiFor,dealWithCards,finishHarvestApi,idleAction,
  owner,placeWithUi,playOccupationWithUi,reload,setupOccupation,state,uiPost}=require("./support/card-batch1.cjs");
const id="D125", setup="E2E_SETUP_D125";
const url=route=>new URL(route,BASE).href;
const actor=v=>(v.harvest?.preview??v.public).players[0];
test("D125 Forest Trader: all four paid options, decline, nonmatching space and replay",{
  timeout:360000,
},async t=>{
  const chrome=process.env.AGRICOLA_CHROME_BIN;
  const browser=await chromium.launch({...(chrome?{executablePath:chrome}:{channel:"chrome"}),headless:true});
  t.after(()=>browser.close());
  const page=await browser.newPage({locale:"ja-JP",viewport:{width:1280,height:850}});
  const errors=[];
  page.on("pageerror",error=>errors.push(error.message));
  await page.goto(BASE);
  await page.waitForFunction(()=>!!state&&!busy);
  const api=apiFor(page);
  const support=setupOccupation(setup,{food:20});
  let view=(await dealWithCards(api,{players:2,cardIds:[id,setup],overrides:{[setup]:support}})).view;
  const quiet=v=>idleAction(v,["forest","clay_pit","copse","grove","hollow"]);
  async function reach(space,first=false){
    view=await advanceUntil(api,view,v=>!v.harvest&&!v.decision&&v.legal.includes(space)&&
      (!first||v.public.workers_placed[0]===0),quiet);
  }
  await reach("lessons");
  await reload(page);
  view=(await playOccupationWithUi(page,setup)).view;
  view=await finishHarvestApi(api,view);
  await reach("lessons");
  await reload(page);
  view=(await playOccupationWithUi(page,id)).view;
  assert.ok(actor(view).played_cards.includes(id));
  view=await finishHarvestApi(api,view);
  async function load(raw){
    const response=await page.request.post(url("/api/load"),{headers:{"content-type":"application/json"},data:raw});
    assert.ok(response.ok(),await response.text());
    view=await response.json(); await reload(page);
    assert.deepEqual((await state(page)).public,view.public);
  }
  async function replay(){
    const raw=(await api("/api/save",{})).save_text;
    const saved=JSON.parse(raw);const before=view.public;
    await load(raw); assert.deepEqual(view.public,before);
    const again=JSON.parse((await api("/api/save",{})).save_text);
    assert.deepEqual(again.game.public,saved.game.public);
    assert.equal(again.game.log.integrity_hash,saved.game.log.integrity_hash);
  }
  async function exercise(space, chosen){
    await reach(space,true);
    const native=space==="forest"?"wood":"clay";
    const pile=view.public.accumulations[space];
    assert.ok(pile>0);
    const before={...owner(view).supply};
    await reload(page);
    const work=await placeWithUi(page,space);
    assert.equal(work.payload.space,space);
    const decision=work.view.decision;
    assert.equal(decision.source_card,id);
    assert.equal(decision.type,"d125_buy_building_resource");
    assert.equal(decision.optional,true);
    const valid=[{good:"wood",food_cost:1},{good:"clay",food_cost:1},{good:"reed",food_cost:1},{good:"stone",food_cost:2}];
    assert.deepEqual(decision.options,valid,"only the four printed single-unit choices");
    for(const bad of [{decision_id:decision.decision_id,good:"grain"},
      {decision_id:decision.decision_id+1,good:"wood"},
      {decision_id:decision.decision_id,good:"wood",amount:2}]){
      const failed=await page.request.post(url("/api/decision"),{data:bad});
      assert.equal(failed.ok(),false,"invalid choice must fail atomically");
      const unchanged=await api("/api/state",{});
      assert.deepEqual(unchanged.public,work.view.public);
      assert.deepEqual(unchanged.decision,decision);
    }
    const reply=await uiPost(page,"/api/decision",()=>page.locator(chosen===null?"#d125Decline":"#d125Buy_"+chosen).click());
    assert.equal(reply.payload.good,chosen);
    const after=actor(reply.view).supply;
    for(const good of ["wood","clay","reed","stone"])
      assert.equal(after[good],before[good]+(good===native?pile:0)+(good===chosen?1:0));
    assert.equal(after.food,before.food-(chosen===null?0:chosen==="stone"?2:1));
    view=await finishHarvestApi(api,reply.view);
    await replay();
  }
  await reach("forest",true);
  const baseline=(await api("/api/save",{})).save_text;
  for(const good of ["wood","clay","reed","stone",null]){
    await load(baseline);
    await exercise("forest",good);
  }
  await exercise("clay_pit","stone");
  await reach("reed_bank");
  const stock=owner(view).supply.food;
  await reload(page);
  const negative=await placeWithUi(page,"reed_bank");
  assert.equal(negative.view.decision,null);
  assert.equal(actor(negative.view).supply.food,stock);
  view=await finishHarvestApi(api,negative.view);
  await replay();
  assert.deepEqual(errors,[]);
});
