"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const h = require("./card-batch3-helpers.cjs");

test("C035: play Lantern House through the browser and pay its wood cost", {timeout: 60000}, async t => {
  const {page, errors, send} = await h.openPage(t);
  const found = await h.findSeed(send, 2, ["C035"], view => view.hand.includes("C035"));
  await h.startGame(send, 2, found.cardSet, found.seed);
  await h.syncPage(page);

  const wood = await h.uiPlay(page, "forest");
  assert.equal(h.player(wood.view).supply.wood, 3);
  await h.syncPage(page);

  const played = await h.uiPlay(page, "meeting_place", async p => {
    await p.locator("#minor").selectOption("C035");
  });
  assert.deepEqual(played.payload.detail, {PlayMinor: {card_id: "C035"}});
  const owner = h.player(played.view);
  assert.equal(owner.supply.wood, 2, "1 wood printed cost");
  assert.ok(owner.played_cards.includes("C035"));
  assert.equal(played.view.hand.includes("C035"), false);
  assert.match(await page.locator("#cardBrowser").textContent(), /C035/);
  assert.deepEqual(errors, []);
});
