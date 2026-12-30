"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const h = require("./card-batch3-helpers.cjs");

test("D025: play Witch's Dance Floor via the Minor Improvement action as a card field", {timeout: 60000}, async t => {
  const {page, errors, send} = await h.openPage(t);
  const found = await h.findSeed(send, 2, ["D025"], view => view.hand.includes("D025"));
  await h.startGame(send, 2, found.cardSet, found.seed);
  await h.syncPage(page);

  const played = await h.uiPlay(page, "meeting_place", async p => {
    await p.locator("#minor").selectOption("D025");
  });
  assert.deepEqual(played.payload.detail, {PlayMinor: {card_id: "D025"}});
  const owner = h.player(played.view);
  assert.ok(owner.played_cards.includes("D025"));
  assert.equal(played.view.hand.includes("D025"), false);
  assert.equal(owner.card_fields.length, 1);
  assert.equal(owner.card_fields[0].spec.card_id, "D025");
  assert.equal(owner.card_fields[0].spec.counts_as_fields, 1);
  assert.deepEqual(owner.card_fields[0].slots, [null]);
  assert.match(await page.locator("#cardBrowser").textContent(), /D025/);
  assert.deepEqual(errors, []);
});
