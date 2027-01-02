"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {openBrowser, client} = require("./optional-choice-helpers.cjs");

// Pool-held: C167 家畜買い取り人 is implemented and unit-tested, but the shared CardPool
// excludes it from the Web implemented deal pool (OtherPlayerInterruptCard kind C167CattleBuyer is outside the live-dispatch allowlist (has_unwired_gameplay_effect)). Without a
// pool entry the card cannot be obtained in the browser, so the Web test
// stays not_run (pool-held).
test("C167: C167 家畜買い取り人 stays out of the Web implemented deal pool for 2/3/4 players", {
  timeout: 120000,
}, async t => {
  const {page} = await openBrowser(t);
  const ui = client(page);
  for (const players of [2, 3, 4]) {
    const view = await ui.api("/api/new", {players, seed: 1, budget: 1, preset: "implemented"});
    const cardIds = view.card_definitions.map(card => card.id);
    assert.ok(!cardIds.includes("C167"),
      "C167 stays held out of the " + players + "-player implemented pool");
  }
});


const {start, finishHarvest, animalCount, saveReload, loadSaveText} = require("./support/verify-batch7.cjs");
const CARD = "C167";
const OFFER = "c167_cattle_buyer";
// Controlled deal supplies the real held effect shape, not a new effect or
// an injected decision. Normal pool membership is tested separately above.
const definition = {id:CARD, kind:"occupation", cost:[], points:0,
  effects:[{OtherPlayerInterruptCard:{kind:"c167_cattle_buyer"}}]};
const owner = v => v.public.players[0];
const food = p => p.supply.food ?? 0;

test("C167: real rival fencing prompts the human browser to buy or decline and replay", {timeout:300000}, async t => {
  const ctx = await start(t, {players:4, cardIds:[CARD], definitions:{[CARD]:definition}});
  const cardSet = ctx.deal.card_set;
  const orders = ["day_laborer", "fishing", "traveling_players", "grain_seeds",
    "clay_pit", "reed_bank", "hollow", "resource_market", "copse", "grove", "forest"];
  async function reach(seed) {
    let view = await ctx.api("/api/new", {players:4, seed, budget:1, card_set:cardSet});
    if (!view.hand.includes(CARD)) return null;
    for (let step=0; step<100; step++) {
      if (view.decision?.type === OFFER) return view;
      assert.equal(view.decision,null, "no unrelated choice in controlled deck");
      if (view.harvest) {
        view = await finishHarvest(ctx.api,view);
        continue;
      }
      if (view.public.finished) return null;
      let space;
      let detail = "None";
      if (!owner(view).played_cards.includes(CARD)) {
        space=["lessons","extra_lessons"].find(id=>view.legal.includes(id));
        if (space) detail={PlayOccupation:{card_id:CARD}};
      }
      if (!space) space=orders.find(id=>view.legal.includes(id));
      assert.ok(space,"a real ordinary action is available in R"+view.public.round);
      view = await ctx.api("/api/play",{space,detail});
    }
    return null;
  }
  let view, seedUsed;
  const seeds=[ctx.seed,...Array.from({length:18},(_,i)=>i+1).filter(seed=>seed!==ctx.seed)];
  for (const seed of seeds) {
    view=await reach(seed);
    if (view) {seedUsed=seed;break;}
  }
  assert.ok(view,"a true CPU Fencing purchase offer must occur: "+seeds.join(","));
  const offer=view.decision;
  t.diagnostic("actual rival fencing C167 seed="+seedUsed+" R"+view.public.round+" actor="+offer.actor);
  assert.equal(offer.player,0);
  assert.equal(offer.source_card,CARD);
  assert.notEqual(offer.actor,0);
  assert.equal(offer.space,"fencing");
  assert.ok(owner(view).played_cards.includes(CARD));
  assert.equal(animalCount(owner(view),"sheep"),0);
  assert.ok(food(owner(view))>=1);
  const index=offer.options.findIndex(option=>option.animal==="sheep");
  assert.ok(index>=0);
  assert.equal(offer.options[index].cost,1);
  const initial=(await ctx.api("/api/save",{})).save_text;
  for (const accept of [false,true]) {
    const before=await loadSaveText(ctx,initial);
    assert.deepEqual(before.public,view.public);
    assert.deepEqual(before.decision,offer);
    await ctx.reload();
    for (const [i,option] of offer.options.entries()) {
      const button=ctx.page.locator("#c167Choice_"+i);
      assert.equal(await button.count(),1);
      assert.match(await button.textContent(),new RegExp("食料"+option.cost));
    }
    const invalid=await ctx.page.request.post(new URL("/api/decision",ctx.page.url()).href,{
      data:{decision_id:offer.decision_id,choice_index:offer.options.length},
    });
    assert.equal(invalid.ok(),false);
    assert.equal((await ctx.api("/api/save",{})).save_text,initial);
    const selector=accept?"#c167Choice_"+index:"#c167Decline";
    const [response]=await Promise.all([
      ctx.page.waitForResponse(r=>new URL(r.url()).pathname==="/api/decision"&&r.request().method()==="POST"),
      ctx.page.locator(selector).click(),
    ]);
    assert.equal(response.ok(),true,await response.text());
    assert.deepEqual(response.request().postDataJSON(),{decision_id:offer.decision_id,choice_index:accept?index:null});
    await ctx.page.waitForFunction(()=>!busy);
    let after=await response.json();
    const projected=after.harvest?.preview?.players?.[0]??owner(after);
    assert.equal(food(projected),food(owner(before))-(accept?1:0));
    assert.equal(animalCount(projected,"sheep"),accept?1:0);
    assert.notEqual(after.decision?.type,OFFER);
    if (after.harvest) after=await finishHarvest(ctx.api,after);
    const saved=(await ctx.api("/api/save",{})).save_text;
    await saveReload(ctx, loaded=>assert.deepEqual(loaded.public,after.public));
    assert.equal((await ctx.api("/api/save",{})).save_text,saved);
  }
  assert.deepEqual(ctx.errors,[]);
});
