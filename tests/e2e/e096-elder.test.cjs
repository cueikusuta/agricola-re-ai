"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {openBrowser, client} = require("./optional-choice-helpers.cjs");

// Pool-held: keep the implemented-deal exclusion independent of the
// controlled-deal R1 effect proof below. No eligibility or pool change.
test("E096: E096 長老 stays out of the Web implemented deal pool for 2/3/4 players", {
  timeout: 120000,
}, async t => {
  const {page} = await openBrowser(t);
  const ui = client(page);
  for (const players of [2, 3, 4]) {
    const view = await ui.api("/api/new", {players, seed: 1, budget: 1, preset: "implemented"});
    const cardIds = view.card_definitions.map(card => card.id);
    assert.ok(!cardIds.includes("E096"),
      "E096 stays held out of the " + players + "-player implemented pool");
  }
});


const {start, saveReload} = require("./support/verify-batch7.cjs");
const CARD = "E096";
// Same registered definition shape as new_mechanism_card_definitions:
// the controlled custom deal is necessary because ordinary E096 is held.
const definition = {id:CARD, kind:"occupation", cost:[], points:0,
  effects:["FreePlayRoundOneLaborStart"]};

for (const accept of [false, true]) {
  test("E096: actual R1 opening " + (accept ? "free self-play" : "decline") +
    " preserves the owner's person and supply and replays", {timeout: 120000}, async t => {
    const ctx = await start(t, {players:2, cardIds:[CARD], definitions:{[CARD]:definition}});
    const before = ctx.view;
    assert.equal(before.public.round, 1);
    assert.deepEqual(before.public.workers_placed, [0,0]);
    assert.ok(before.hand.includes(CARD));
    assert.equal(before.decision?.type, "e096_free_play");
    assert.equal(before.decision.player, 0);
    assert.equal(before.decision.source_card, CARD);
    assert.match(await ctx.page.locator("#notice").textContent(), /長老/);
    const save = (await ctx.api("/api/save", {})).save_text;
    await saveReload(ctx, loaded => {
      assert.deepEqual(loaded.public, before.public);
      assert.deepEqual(loaded.decision, before.decision);
    });
    assert.equal((await ctx.api("/api/save", {})).save_text, save);
    const invalid = await ctx.page.request.post(new URL("/api/decision", ctx.page.url()).href, {
      data:{decision_id:before.decision.decision_id,e096_play:true,card_id:"A085"},
    });
    assert.equal(invalid.ok(),false);
    assert.equal((await ctx.api("/api/save", {})).save_text,save);
    const committed = await ctx.uiPost("/api/decision", () =>
      ctx.page.locator(accept ? "#e096Accept" : "#e096Decline").click());
    assert.equal(committed.ok,true,committed.text);
    const after = committed.view;
    assert.equal(after.public.round,1);
    assert.equal(after.public.workers_placed[0],0);
    assert.deepEqual(after.public.players[0].supply,before.public.players[0].supply);
    assert.equal(after.public.players[0].played_cards.includes(CARD),accept);
    assert.equal(after.hand.includes(CARD),!accept);
    assert.notEqual(after.decision?.type,"e096_free_play");
    const finalSave = (await ctx.api("/api/save", {})).save_text;
    await saveReload(ctx, loaded => assert.deepEqual(loaded.public, after.public));
    assert.equal((await ctx.api("/api/save", {})).save_text,finalSave);
    assert.deepEqual(ctx.errors,[]);
  });
}
