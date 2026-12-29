"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const h = require("./card-batch3-helpers.cjs");

test("C117: gain 1 wood when using a space adjacent to the player's own worker", {timeout: 60000}, async t => {
  const {page, errors, send} = await h.openPage(t);
  const found = await h.findSeed(send, 2, ["C117"], view => view.hand.includes("C117"));
  await h.startGame(send, 2, found.cardSet, found.seed);
  await h.syncPage(page);

  const hired = await h.uiPlay(page, "lessons", async p => {
    await p.locator("#occupation").selectOption("C117");
  });
  assert.deepEqual(hired.payload.detail, {PlayOccupation: {card_id: "C117"}});
  assert.ok(h.player(hired.view).played_cards.includes("C117"));
  await h.syncPage(page);

  await h.uiPlay(page, "day_laborer");
  await h.syncPage(page);

  const first = await h.uiPlay(page, "forest");
  assert.equal(h.player(first.view).supply.wood, 3, "forest alone gives no C117 bonus");
  await h.syncPage(page);

  const second = await h.uiPlay(page, "clay_pit");
  const owner = h.player(second.view);
  assert.equal(owner.supply.wood, 4, "adjacent Clay Pit grants 1 extra wood");
  assert.equal(owner.supply.clay, 2);
  assert.deepEqual(errors, []);
});
