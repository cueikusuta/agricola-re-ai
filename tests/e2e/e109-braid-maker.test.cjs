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


// The d131_payments hint is named for its original user but is populated
// from the same canonical affordable major-via-minor candidates for E109.
for (const space of ["meeting_place", "major_improvement"]) {
  test(`E109: Basketry costs exactly 1 reed and 1 stone via ${space}`, {
    timeout: 300000,
  }, async t => {
    const CARD = "E109", SETUP = "E2E_SETUP_E109_BASKET";
    const ctx = await start(t, {
      players: 2,
      cardIds: [CARD, SETUP],
      definitions: {[SETUP]: richOccupation(SETUP, [], {food: 30, reed: 1, stone: 1})},
    });
    const {api, page, errors} = ctx;
    let view = await openHand(ctx, SETUP, CARD);
    view = await playOccupation(ctx, CARD);
    assert.ok(view.public.players[0].played_cards.includes(CARD));
    view = await driveQuiet(api, view, v =>
      !v.harvest && !v.decision && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && v.legal.includes(space) &&
      v.detail_hints?.[space]?.improvements?.includes("basketry"), undefined, 400);

    // A real free action reduces any accumulated excess to the exact reduced
    // price, ensuring the unmodified printed 2+2 purchase could not succeed.
    for (const good of ["reed", "stone"]) {
      const amount = view.public.players[0].supply[good] ?? 0;
      assert.ok(amount >= 1);
      if (amount > 1) view = await api("/api/free", {
        action: {DiscardGood: {good, quantity: amount - 1}},
      });
    }
    const before = view.public.players[0];
    assert.equal(before.supply.reed, 1);
    assert.equal(before.supply.stone, 1);
    assert.equal(before.improvements.includes("basketry"), false);
    assert.ok(view.detail_hints[space].improvements.includes("basketry"));

    await ctx.reload();
    await ctx.openSpace(space);
    await page.locator("#buyKind").selectOption("major");
    if (space === "meeting_place") {
      assert.deepEqual(view.detail_hints[space].d131_payments.basketry, [0]);
      await page.locator("#d131Major").selectOption("basketry");
      await page.locator("#d131Tender").selectOption("0");
    } else {
      await page.locator("#buy").selectOption("basketry");
      await page.locator("#mode").selectOption("Pay");
    }
    const [sent, bought] = await Promise.all([
      page.waitForRequest(r => r.method() === "POST" && new URL(r.url()).pathname === "/api/play"),
      ctx.uiPost("/api/play", () => page.locator("#confirm").click()),
    ]);
    assert.equal(bought.ok, true, bought.text);
    const posted = sent.postDataJSON();
    assert.equal(posted.space, space);
    const detail = posted.detail.WithCostSubstitution?.detail ?? posted.detail;
    assert.equal(detail.BuyWithMode.improvement, "basketry");
    assert.equal(detail.BuyWithMode.mode, "Pay");
    const after = bought.view.public.players[0];
    assert.ok(after.improvements.includes("basketry"));
    assert.equal(after.supply.reed ?? 0, 0);
    assert.equal(after.supply.stone ?? 0, 0);
    assert.equal(after.supply.wood ?? 0, before.supply.wood ?? 0);
    assert.equal(after.supply.clay ?? 0, before.supply.clay ?? 0);
    assert.equal(bought.view.public.improvement_market.includes("basketry"), false);

    const committed = (await api("/api/save", {})).save_text;
    const loaded = await loadSaveText(ctx, committed);
    assert.deepEqual(loaded.public, bought.view.public);
    assert.equal((await api("/api/save", {})).save_text, committed);
    assert.deepEqual(errors, []);
  });
}
