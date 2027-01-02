"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const h = require("./card-batch3-helpers.cjs");

test("D009: exchange 2 sheep for a boar and cattle through the browser and pass the card left", {timeout: 60000}, async t => {
  const {page, errors, send} = await h.openPage(t);
  const found = await h.findSeed(send, 2, ["D009"], view => view.hand.includes("D009"));
  await h.startGame(send, 2, found.cardSet, found.seed);
  await h.resolveHarvest(send, await h.play(send, "forest"));
  await h.resolveHarvest(send, await h.play(send, "day_laborer"));
  await h.resolveHarvest(send, await h.play(send, "forest"));
  await h.resolveHarvest(send, await h.play(send, "fishing"));
  await h.resolveHarvest(send, await h.play(send, "fencing", {Fence: {pastures: [[6, 7]]}}));
  await h.resolveHarvest(send, await h.play(send, "sheep_market", {
    Animals: {
      animal: "sheep", to_pastures: [[0, 2]], to_stables: [],
      pet: false, cook: 0, discard: 1, to_cards: [],
    },
  }));
  await h.syncPage(page);

  const played = await h.uiPlay(page, "meeting_place", async p => {
    await p.locator("#minor").selectOption("D009");
  });
  assert.deepEqual(played.payload.detail, {PlayMinor: {card_id: "D009"}});
  const owner = h.player(played.view);
  assert.deepEqual(owner.pastures.map(p => [p.animal, p.quantity]), [["boar", 1]]);
  assert.equal(owner.pet, "cattle");
  assert.equal(owner.played_cards.includes("D009"), false, "D009 passes to the left neighbour");
  assert.equal(played.view.hand.includes("D009"), false);
  assert.deepEqual(errors, []);
});
