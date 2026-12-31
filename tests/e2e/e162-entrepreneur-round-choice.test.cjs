"use strict";
const assert = require("node:assert/strict");
const {test} = require("node:test");
const h = require("./card-batch3-helpers.cjs");
const CARD = "E162";
const reserve = v => v.public.card_accumulations?.["0"]?.[CARD]?.food ?? 0;
const owner = v => h.player(v);
const allGoods = ["wood","clay","reed","stone"];
const fillers = ["day_laborer","fishing","grain_seeds","forest","clay_pit","reed_bank"];
const nextRound = async (send, view, round) => {
  for (let i=0; i<8 && view.public.round<round; i++) {
    assert.equal(view.decision, null, "no other optional decisions in controlled deal");
    assert.equal(view.harvest, null, "no harvest before R4 opens");
    const space = fillers.find(s => view.legal.includes(s));
    assert.ok(space, "ordinary filler available");
    view = await h.play(send, space, "None");
  }
  assert.equal(view.public.round, round);
  return view;
};

test("E162: genuine round openings offer deposit, discard, and decline with explicit missing-resource choice and replay",
  {timeout:180000}, async t=>{
  const {page,send,errors}=await h.openPage(t);
  const {seed,cardSet}=await h.findSeed(send,3,[CARD],v=>v.hand.includes(CARD)&&v.legal.includes("lessons"));
  let view=await h.startGame(send,3,cardSet,seed);
  await h.syncPage(page);
  view=(await h.uiPlay(page,"lessons",p=>p.locator("#occupation").selectOption(CARD))).view;
  assert.ok(owner(view).played_cards.includes(CARD));
  assert.equal(reserve(view),0);
  const replay=async v=>{
    const saved=(await send("/api/save",{})).save_text;
    const response=await page.request.post(h.endpoint("/api/load"),{headers:{"content-type":"application/json"},data:saved});
    assert.ok(response.ok(),await response.text());
    assert.deepEqual((await response.json()).public,v.public);
    assert.equal((await send("/api/save",{})).save_text,saved);
  };
  const refuse=async(v,answer)=>{
    const response=await page.request.post(h.endpoint("/api/decision"),{data:{decision_id:v.decision.decision_id,...answer}});
    assert.equal(response.ok(),false);
    const state=await page.request.get(h.endpoint("/api/state"));
    assert.ok(state.ok());
    const after=await state.json();
    assert.deepEqual(after.public,v.public);
    assert.deepEqual(after.decision,v.decision);
  };
  for (const [round,action] of [[2,"deposit"],[3,"discard"],[4,"decline"]]) {
    view=await nextRound(send,view,round);
    assert.equal(view.decision?.type,"e162_entrepreneur");
    assert.equal(view.decision.source_card,CARD);
    const supply={...owner(view).supply}, held=reserve(view), quota=view.public.work_quota;
    const missing=allGoods.filter(g=>supply[g]===0);
    assert.deepEqual(view.decision.goods,missing);
    assert.equal(view.decision.can_deposit,supply.food>0);
    assert.equal(view.decision.can_discard,held>0);
    await h.syncPage(page);
    if(action==="deposit"){
      assert.ok(supply.food>0);
      assert.equal(held,0);
      assert.ok(missing.length>=2,"non-first missing resource can be chosen");
      await refuse(view,{e162_action:"discard",good:missing[0]});
      await refuse(view,{e162_action:"deposit",good:"food"});
    }
    if(action==="discard"){
      assert.ok(supply.food>0,"discard is legal even when depositing is also possible");
      assert.equal(held,1);
      const existing=allGoods.find(g=>supply[g]>0);
      assert.ok(existing);
      await refuse(view,{e162_action:"discard",good:existing});
    }
    const good=missing.at(-1)??null;
    const selector=action==="decline"?"#e162Decline":`#e162_${action}_${good??"none"}`;
    const receipt=await h.uiDecision(page,()=>page.locator(selector).click());
    view=receipt.view;
    assert.equal(receipt.payload.e162_action,action);
    assert.equal(owner(view).supply.food,supply.food-Number(action==="deposit"));
    assert.equal(reserve(view),held+Number(action==="deposit")-Number(action==="discard"));
    for(const g of allGoods)assert.equal(owner(view).supply[g],supply[g]+Number(action!=="decline"&&g===good));
    assert.deepEqual(view.public.work_quota,quota);
    assert.equal(view.decision,null);
    await replay(view);
  }
  assert.deepEqual(errors,[]);
});
