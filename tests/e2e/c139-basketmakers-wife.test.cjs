"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, idle, playOccupation, richOccupation, saveReload, start,
} = require("./support/verify-batch24.cjs");

const owner = view => view.public.players[0];

// C139 printed gains are separate from the ordinary board occupation fee.
// Test the first occupation (free Lessons) and a later occupation (1 food).
// The anytime window ruling is still held; these are only ordinary own-turn
// exchanges, not evidence for acting in another seat's window.
for (const paid of [false, true]) {
  test(`C139: ${paid ? "paid 4p Lessons" : "free 3p Lessons"} gives both printed resources and permits own-turn exchange`, {
    timeout: 300000,
  }, async t => {
    const setup = "E2E_SETUP_C139";
    const ctx = await start(t, {
      players: paid ? 4 : 3,
      cardIds: paid ? ["C139", setup] : ["C139"],
      definitions: paid ? {[setup]: richOccupation(setup)} : {},
    });
    const {api, page, errors} = ctx;
    const ready = (v, id) => v.legal.includes("lessons") &&
      v.public.active_player === 0 && v.public.workers_placed[0] === 0 &&
      !v.decision && !v.harvest && v.hand.includes(id);
    let view = ctx.view;
    if (paid) {
      view = await driveUntil(api, view, v => ready(v, setup), idle, 400);
      view = await playOccupation(ctx, setup);
    }
    view = await driveUntil(api, view, v => ready(v, "C139"), idle, 700);
    const earlier = owner(view).played_cards.filter(id =>
      view.card_definitions.some(card => card.id === id && card.kind === "occupation"));
    assert.equal(earlier.length, Number(paid));
    const fee = paid ? 1 : 0;
    const before = {...owner(view).supply};
    const round = view.public.round;
    view = await playOccupation(ctx, "C139");
    assert.ok(owner(view).played_cards.includes("C139"));
    assert.equal(view.public.round, round);
    assert.equal(view.harvest, null);
    assert.equal(owner(view).supply.reed, before.reed + 1, "on play gains 1 reed");
    assert.equal(owner(view).supply.food, before.food + 1 - fee,
      "on play gains 1 food after the normal Lessons fee is paid");

    // In the paid case the real setup supplies more than one reed: test
    // repeatability in this actual own-turn window rather than a forced state.
    for (let i = 0; i < (paid ? 2 : 1); i++) {
      const exchangeIndex = (view.free_action_hints?.exchanges ?? [])
        .findIndex(item => item.CardAnytime?.card_id === "C139");
      assert.ok(exchangeIndex >= 0, "the anytime reed-for-food exchange is offered");
      const reedBefore = owner(view).supply.reed;
      const foodBefore = owner(view).supply.food;
      await ctx.reload();
      await page.locator("#free").click();
      await page.locator("#freeKind").selectOption(`exchange:${exchangeIndex}`);
      const sent = page.waitForRequest(r => new URL(r.url()).pathname === "/api/free" &&
        r.method() === "POST");
      const exchanged = await ctx.uiPost("/api/free", () => page.locator("#confirm").click());
      assert.equal(exchanged.ok, true, exchanged.text);
      assert.equal((await sent).postDataJSON().action.CardAnytime.card_id, "C139");
      assert.equal(owner(exchanged.view).supply.reed, reedBefore - 1, "pays 1 reed");
      assert.equal(owner(exchanged.view).supply.food, foodBefore + 2, "gains 2 food");
      view = exchanged.view;
    }
    // A free first Lessons with no starting reed exhausts the exchange.
    if (owner(view).supply.reed === 0) {
      assert.ok(!(view.free_action_hints?.exchanges ?? [])
        .some(item => item.CardAnytime?.card_id === "C139"),
      "no further exchange without reed");
    }
    const saved = JSON.parse((await api("/api/save", {})).save_text);
    await saveReload(ctx, loaded => assert.deepEqual(loaded.public, view.public));
    assert.equal(JSON.parse((await api("/api/save", {})).save_text).game.log.integrity_hash,
      saved.game.log.integrity_hash);
    assert.deepEqual(errors, []);
  });
}
