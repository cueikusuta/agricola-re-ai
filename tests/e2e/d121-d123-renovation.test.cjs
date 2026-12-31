"use strict";
const assert=require("node:assert/strict");
const {test}=require("node:test");
const {connectBrowser} = require("./support/browser.cjs");
const {BASE,advanceUntil,apiFor,dealWithCards,finishHarvestApi,idleAction,
  owner,openSpace,playOccupationWithUi,reload,setupOccupation,state,uiPost}=require("./support/card-batch1.cjs");
const url=route=>new URL(route,BASE).href;
const actor=v=>(v.harvest?.preview??v.public).players[0];

async function scenario(t,id){
  const chrome=process.env.AGRICOLA_CHROME_BIN;
  const browser=await connectBrowser({...(chrome?{executablePath:chrome}:{channel:"chrome"}),headless:true});
  t.after(()=>browser.close());
  const page=await browser.newPage({locale:"ja-JP",viewport:{width:1280,height:850}});
  const errors=[];page.on("pageerror",error=>errors.push(error.message));
  await page.goto(BASE);await page.waitForFunction(()=>!!state&&!busy);
  const api=apiFor(page),setup="E2E_SETUP_"+id;
  const support=setupOccupation(setup,{wood:15,clay:15,reed:10,food:30});
  let view=(await dealWithCards(api,{players:2,cardIds:[id,setup],overrides:{[setup]:support}})).view;
  const quiet=v=>idleAction(v,["day_laborer","fishing","traveling_players","meeting_place"]);
  async function reach(space){
    view=await advanceUntil(api,view,v=>!v.harvest&&!v.decision&&v.legal.includes(space),quiet);
  }
  async function occ(card){
    await reach("lessons");await reload(page);
    view=(await playOccupationWithUi(page,card)).view;
    assert.ok(actor(view).played_cards.includes(card));
    view=await finishHarvestApi(api,view);
  }
  async function replay(){
    const raw=(await api("/api/save",{})).save_text;
    const saved=JSON.parse(raw);
    const response=await page.request.post(url("/api/load"),{headers:{"content-type":"application/json"},data:raw});
    assert.ok(response.ok(),await response.text());
    assert.deepEqual((await response.json()).public,view.public);
    const again=JSON.parse((await api("/api/save",{})).save_text);
    assert.deepEqual(again.game.public,saved.game.public);
    assert.equal(again.game.log.integrity_hash,saved.game.log.integrity_hash);
    await reload(page);assert.deepEqual((await state(page)).public,view.public);
  }
  async function renovate(expectedClay,expectedReed){
    await reach("house_redevelopment");
    const before={...owner(view).supply};
    assert.equal(String(owner(view).house).toLowerCase(),"wood");
    await reload(page);await openSpace(page,"house_redevelopment");
    await page.locator("#buy").selectOption("");
    const result=await uiPost(page,"/api/play",()=>page.locator("#confirm").click());
    assert.equal(result.payload.space,"house_redevelopment");
    const p=actor(result.view);
    assert.equal(String(p.house).toLowerCase(),"clay");
    assert.equal(p.supply.clay,before.clay-expectedClay);
    assert.equal(p.supply.reed,before.reed-expectedReed);
    view=await finishHarvestApi(api,result.view);await replay();
  }
  async function build(expected){
    await reach("farm_expansion");
    const before=owner(view);
    const cell=view.detail_hints.farm_expansion.room_cells[0];
    assert.ok(Number.isInteger(cell));
    const prior={...before.supply};
    await reload(page);await openSpace(page,"farm_expansion");
    await page.locator("#rooms").fill(String(cell));
    const result=await uiPost(page,"/api/play",()=>page.locator("#confirm").click());
    assert.equal(result.payload.space,"farm_expansion");
    const p=actor(result.view);
    assert.equal(p.farm.filter(c=>c.tile==="Room").length,before.farm.filter(c=>c.tile==="Room").length+1);
    for(const [good,delta] of Object.entries(expected))assert.equal(p.supply[good],prior[good]+delta);
    view=await finishHarvestApi(api,result.view);await replay();
  }
  await occ(setup);await occ(id);
  return{renovate,build,get view(){return view;},errors};
}
test("D121 Clay Plasterer: actual one-clay renovation and three-clay room, canonical replay",{timeout:360000},async t=>{
  const ctx=await scenario(t,"D121");
  await ctx.renovate(1,1);
  await ctx.build({clay:-3,reed:-2,wood:0,stone:0});
  assert.deepEqual(ctx.errors,[]);
});
test("D123 Renovation Preparer: actual wood room +2 clay, clay room +2 stone and replay",{timeout:360000},async t=>{
  const ctx=await scenario(t,"D123");
  await ctx.build({wood:-5,reed:-2,clay:2,stone:0});
  await ctx.renovate(3,1);
  await ctx.build({clay:-5,reed:-2,stone:2,wood:0});
  assert.deepEqual(ctx.errors,[]);
});