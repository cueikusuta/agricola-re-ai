"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveQuiet, finishHarvest, openHand, playOccupation, richOccupation, start,
} = require("./support/verify-batch25.cjs");
const {loadSaveText} = require("./support/verify-batch2.cjs");

// The normal E109 definition is dealt unchanged; the setup occupation
// supplies only resources through a real Lessons action.
test("E109: actual owner feeds with reed once per harvest, declines, and replays", {
  timeout: 300000,
}, async t => {
  const CARD = "E109", SETUP = "E2E_SETUP_E109";
  const ctx = await start(t, {
    players: 2,
    cardIds: [CARD, SETUP],
    definitions: {[SETUP]: richOccupation(SETUP, [], {food: 30, reed: 3})},
  });
  const {api, page, errors} = ctx;
  let view = await openHand(ctx, SETUP, CARD);
  assert.ok(view.hand.includes(CARD));
  view = await playOccupation(ctx, CARD);
  assert.ok(view.public.players[0].played_cards.includes(CARD));
  assert.equal(view.hand.includes(CARD), false);

  for (const [round, accept] of [[4, true], [7, false], [9, true]]) {
    view = await driveQuiet(api, view, v => !!v.harvest);
    assert.equal(view.public.round, round);
    assert.equal(view.harvest.phase, "feeding");
    const before = view.harvest.preview.players[0];
    assert.equal(before.family, 2);
    assert.ok(before.supply.reed >= 1);
    assert.ok(before.supply.food >= 4);
    const choices = view.feeding_hints.spend_choices.filter(c => c.card_id === CARD);
    assert.equal(choices.length, 1);
    assert.equal(choices[0].index, 0);
    assert.deepEqual(choices[0].option.costs, [["reed", 1]]);
    assert.deepEqual(choices[0].option.gain_goods, [["food", 2]]);
    const quote = view.feeding_hints.spend_supply;
    assert.equal(quote.reed, before.supply.reed);
    assert.equal(quote.food, before.supply.food);

    await ctx.reload();
    await page.getByRole("button", {name: "収穫の詳細を指定", exact: true}).click();
    const checkbox = page.locator("#harvestSpend_E109");
    assert.equal(await checkbox.count(), 1);
    assert.equal(await checkbox.isChecked(), false);
    if (accept) await checkbox.check();
    const [sent, response] = await Promise.all([
      page.waitForRequest(r => r.method() === "POST" && new URL(r.url()).pathname === "/api/harvest"),
      ctx.uiPost("/api/harvest", () => page.locator("#confirm").click()),
    ]);
    assert.equal(response.ok, true, response.text);
    const feeding = sent.postDataJSON().feeding;
    if (accept) assert.deepEqual(feeding.spend_choices, {E109: 0});
    else assert.equal(Object.hasOwn(feeding.spend_choices ?? {}, CARD), false);

    assert.equal(response.view.harvest.phase, "breeding");
    const projected = response.view.harvest.preview.players[0];
    assert.equal(projected.supply.reed, before.supply.reed - Number(accept));
    assert.equal(projected.supply.food, before.supply.food - 4 + (accept ? 2 : 0));
    assert.equal(projected.begging, before.begging);
    view = await finishHarvest(api, response.view);
    assert.equal(view.public.round, round + 1);
    const committed = view.public.players[0];
    assert.equal(committed.supply.reed, projected.supply.reed);
    assert.equal(committed.supply.food, projected.supply.food);
    assert.equal(committed.begging, projected.begging);

    const saved = await api("/api/save", {});
    const loaded = await loadSaveText(ctx, saved.save_text);
    assert.deepEqual(loaded.public, view.public);
    assert.equal((await api("/api/save", {})).save_text, saved.save_text);
    view = loaded;
  }
  assert.deepEqual(errors, []);
});
