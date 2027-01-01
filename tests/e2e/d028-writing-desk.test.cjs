"use strict";
const assert=require("node:assert/strict");
const {test}=require("node:test");
const {connectBrowser} = require("./support/browser.cjs");
const {BASE,advanceUntil,apiFor,dealWithCards,finishHarvestApi,idleAction,
  owner,playMinorWithUi,playOccupationWithUi,reload,setupOccupation,state,uiPost}=require("./support/card-batch1.cjs");
const id="D028",url=r=>new URL(r,BASE).href;
const actor=v=>(v.harvest?.preview??v.public).players[0];
test("D028 Writing Desk: actual Lessons, exact two-food replacement, decline and canonical replay",{
  timeout:300000,
},async t=>{
  const chrome=process.env.AGRICOLA_CHROME_BIN;
  const browser=await connectBrowser({...(chrome?{executablePath:chrome}:{channel:"chrome"}),headless:true});
  t.after(()=>browser.close());
  const page=await browser.newPage({locale:"ja-JP",viewport:{width:1280,height:850}});
  const errors=[];page.on("pageerror",e=>errors.push(e.message));
  await page.goto(BASE);await page.waitForFunction(()=>!!state&&!busy);
  const api=apiFor(page);
  const [a,b,c,d]=["A","B","C","D"].map(s=>"E2E_OCC_D028_"+s);
  const defs={[a]:setupOccupation(a,{food:25,wood:4}),[b]:setupOccupation(b,{}),
    [c]:setupOccupation(c,{}),[d]:{...setupOccupation(d,{}),cost:[["food",1]]}};
  let view=(await dealWithCards(api,{players:2,cardIds:[id,a,b,c,d],overrides:defs})).view;
  async function reach(space){
    view=await advanceUntil(api,view,v=>!v.harvest&&!v.decision&&v.legal.includes(space),idleAction);
  }
  for(const occ of [a,b]){
    await reach("lessons");await reload(page);
    view=(await playOccupationWithUi(page,occ)).view;view=await finishHarvestApi(api,view);
  }
  await reach("meeting_place");
  const wood=owner(view).supply.wood;
  await reload(page);view=(await playMinorWithUi(page,id)).view;
  assert.equal(actor(view).supply.wood,wood-1);assert.ok(actor(view).played_cards.includes(id));
  view=await finishHarvestApi(api,view);
  await reach("lessons");
  const baseline=(await api("/api/save",{})).save_text;
  async function load(raw){
    const response=await page.request.post(url("/api/load"),{headers:{"content-type":"application/json"},data:raw});
    assert.ok(response.ok(),await response.text());
    view=await response.json();await reload(page);
    assert.deepEqual((await state(page)).public,view.public);
  }
  for(const accept of [true,false]){
    await load(baseline);
    const pre=owner(view).supply.food;
    assert.ok(view.hand.includes(c)&&view.hand.includes(d));
    const work=await playOccupationWithUi(page,c);
    const decision=work.view.decision;
    assert.equal(decision?.source_card,id);
    assert.equal(decision.type,"after_worker_occupation");
    const index=decision.options.findIndex(x=>x.card_id===d);
    assert.ok(index>=0);
    const reply=await uiPost(page,"/api/decision",()=>page.locator(accept?"#awOccChoice_"+index:"#awOccDecline").click());
    assert.equal(reply.payload.choice_index,accept?index:null);
    assert.ok(actor(reply.view).played_cards.includes(c));
    assert.equal(actor(reply.view).played_cards.includes(d),accept);
    assert.equal(actor(reply.view).supply.food,pre-1-(accept?2:0),
      "normal Lesson fee plus D028's replacement cost, never extra printed cost");
    assert.equal(reply.view.hand.includes(d),!accept);
    view=await finishHarvestApi(api,reply.view);
    const raw=(await api("/api/save",{})).save_text,saved=JSON.parse(raw),before=view.public;
    await load(raw);assert.deepEqual(view.public,before);
    const again=JSON.parse((await api("/api/save",{})).save_text);
    assert.deepEqual(again.game.public,saved.game.public);
    assert.equal(again.game.log.integrity_hash,saved.game.log.integrity_hash);
  }
  assert.deepEqual(errors,[]);
});
