"use strict";
const assert=require("node:assert/strict");
const {test}=require("node:test");
const {connectBrowser} = require("./support/browser.cjs");
const {BASE,advanceUntil,apiFor,dealWithCards,finishHarvestApi,idleAction,
 owner,placeWithUi,playOccupationWithUi,reload,state}=require("./support/card-batch1.cjs");
const id="D156",url=r=>new URL(r,BASE).href;
const publicNow=v=>v.harvest?.preview??v.public;
const counters=v=>{const p=publicNow(v);const x=p.card_accumulations?.[0]?.[id]??{};
 return [x.grain??0,x.food??0];};
test("D156 Retail Dealer: actual four-player market receipts, exhaustion and non-market negative",{
  timeout:360000,
},async t=>{
  const chrome=process.env.AGRICOLA_CHROME_BIN;
  const browser=await connectBrowser({...(chrome?{executablePath:chrome}:{channel:"chrome"}),headless:true});
  t.after(()=>browser.close());
  const page=await browser.newPage({locale:"ja-JP",viewport:{width:1280,height:850}});
  const errors=[];page.on("pageerror",e=>errors.push(e.message));
  await page.goto(BASE);await page.waitForFunction(()=>!!state&&!busy);
  const api=apiFor(page);
  let view=(await dealWithCards(api,{players:4,cardIds:[id]})).view;
  async function reach(space){
    view=await advanceUntil(api,view,v=>!v.harvest&&!v.decision&&v.legal.includes(space),idleAction);
  }
  await reach("lessons");
  const before={...owner(view).supply};
  await reload(page);view=(await playOccupationWithUi(page,id)).view;
  assert.ok(publicNow(view).players[0].played_cards.includes(id));
  assert.equal(publicNow(view).players[0].supply.grain,before.grain,"on-card stock is not loose stock");
  assert.deepEqual(counters(view),[3,3]);
  view=await finishHarvestApi(api,view);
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
  await reach("forest");
  await reload(page);
  const negative=await placeWithUi(page,"forest");
  assert.deepEqual(counters(negative.view),[3,3],"other actions and CPU market uses do not release reserve");
  view=await finishHarvestApi(api,negative.view);await replay();
  for(let i=0;i<4;i++){
    await reach("resource_market");
    const stock={...owner(view).supply};
    assert.deepEqual(counters(view),[Math.max(3-i,0),Math.max(3-i,0)]);
    await reload(page);
    const market=await placeWithUi(page,"resource_market");
    assert.equal(market.payload.space,"resource_market");
    const supply=publicNow(market.view).players[0].supply;
    const gain=Number(i<3);
    assert.equal(supply.grain,stock.grain+gain);
    assert.equal(supply.food,stock.food+1+gain);
    assert.equal(supply.reed,stock.reed+1);
    assert.equal(supply.stone,stock.stone+1);
    assert.deepEqual(counters(market.view),[Math.max(2-i,0),Math.max(2-i,0)]);
    view=await finishHarvestApi(api,market.view);await replay();
  }
  assert.deepEqual(errors,[]);
});
