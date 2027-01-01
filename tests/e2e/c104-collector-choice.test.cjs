"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, playOccupation, saveReload, setupOccupation, start, quietPick, animalCount,
} = require("./support/verify-batch16.cjs");

const stock = ["wood","clay","reed","stone","food","grain","vegetable"];
const livestock = ["sheep","boar","cattle"];
const all = [...stock,...livestock];
const uses = view => view.public.card_action_spaces.spaces.C104.effect.Collector.uses;

test("C104 selects exactly 6/7/8/9 distinct goods by ordinary Web play, then begging only", {
  timeout: 300000,
}, async t => {
  const setup=setupOccupation("E2E_SETUP_C104_PICK", {wood:10,food:28});
  const ctx=await start(t, {
    players: 2, cardIds: ["C104","E2E_SETUP_C104_PICK"],
    definitions: {E2E_SETUP_C104_PICK:setup},
  });
  const {api,page,errors}=ctx;
  let view=await playOccupation(ctx,"E2E_SETUP_C104_PICK");
  view=await driveUntil(api,view,
    v=>v.legal.includes("lessons") && v.public.workers_placed[0]===0 &&
      v.public.active_player===0 && !v.decision && !v.harvest && v.hand.includes("C104"),
    quietPick,400);
  view=await playOccupation(ctx,"C104");
  assert.ok(view.public.players[0].played_cards.includes("C104"));
  // Real paid stables keep the later selected six species-goods from being
  // silently discarded; C089/E012 are not in the deal.
  view=await driveUntil(api,view,
    v=>v.legal.includes("farm_expansion") && v.public.workers_placed[0]===0 &&
      v.public.active_player===0 && !v.decision && !v.harvest &&
      v.public.players[0].supply.wood>=6, quietPick,400);
  const cells=view.public.players[0].farm.map((c,i)=>c.tile==="Empty"&&!c.stable?i:-1).filter(i=>i>=0).slice(0,3);
  assert.equal(cells.length,3);
  view=await api("/api/play",{space:"farm_expansion",detail:{Build:{rooms:[],stables:cells}}});
  assert.equal(view.public.players[0].farm.filter(c=>c.stable).length,3);
  const choices=[
    ["clay","reed","stone","food","grain","vegetable"],
    ["wood","clay","reed","stone","food","grain","sheep"],
    [...stock,"boar"],
    [...stock,"sheep","cattle"],
    [],
  ];
  for(let i=0;i<choices.length;i++){
    view=await driveUntil(api,view,
      v=>v.legal.includes("collector") && v.public.workers_placed[0]===0 &&
        v.public.active_player===0 && !v.decision && !v.harvest, quietPick,400);
    assert.equal(uses(view),i);
    const before=view.public.players[0];
    await ctx.reload();
    await ctx.openSpace("collector");
    const checked=choices[i];
    if(checked.length===0){
      assert.equal(await page.locator("#collectorNoGoods").count(),1);
      assert.equal(await page.locator("#collector_wood").count(),0);
    }else {
      assert.equal(await page.locator("#collectorCount").count(),1);
      for(const good of all)assert.equal(await page.locator("#collector_"+good).count(),1);
      for(const good of checked)await page.locator("#collector_"+good).check();
      assert.match(await page.locator("#collectorCount").textContent(),new RegExp(checked.length+"/"+checked.length));
    }
    const [response]=await Promise.all([
      page.waitForResponse(r=>r.request().method()==="POST"&&new URL(r.url()).pathname==="/api/play"),
      page.locator("#confirm").click(),
    ]);
    const responseText=await response.text();
    assert.ok(response.ok(),responseText);
    const payload=response.request().postDataJSON();
    assert.equal(payload.space,"collector");
    assert.ok(Number.isInteger(payload.detail.CardActionSpaceChoice.option));
    if(i===0)assert.ok(payload.detail.CardActionSpaceChoice.option>0,"nondefault goods mask actually submitted");
    view=JSON.parse(responseText);
    assert.equal(uses(view),i+1);
    assert.equal(view.public.players[0].begging,before.begging+1,"one begging marker for every use");
    for(const good of stock)assert.equal(view.public.players[0].supply[good],before.supply[good]+Number(checked.includes(good)),good+" exact selection");
    for(const a of livestock)assert.equal(animalCount(view.public.players[0],a),animalCount(before,a)+Number(checked.includes(a)),a+" exact housed selection");
    await saveReload(ctx,loaded=>{
      assert.equal(uses(loaded),i+1);
      assert.deepEqual(loaded.public.players[0],view.public.players[0]);
    });
  }
  assert.deepEqual(errors,[]);
});
