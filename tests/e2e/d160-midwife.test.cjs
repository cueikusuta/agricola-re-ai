"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const h = require("./card-batch3-helpers.cjs");

test("D160: gain 1 grain when another player's first turn of a round is family growth", {timeout: 120000}, async t => {
  const {page, errors, send} = await h.openPage(t);
  const found = await h.findSeed(send, 4, ["D160"], view => view.hand.includes("D160"));
  let view = await h.resolveHarvest(send, await h.startGame(send, 4, found.cardSet, found.seed));
  await h.syncPage(page);

  const played = await h.uiPlay(page, "lessons", async p => {
    await p.locator("#occupation").selectOption("D160");
  });
  assert.deepEqual(played.payload.detail, {PlayOccupation: {card_id: "D160"}});
  assert.ok(h.player(played.view).played_cards.includes("D160"));
  assert.equal(h.player(played.view).supply.grain, 0);
  view = played.view;

  let reacted = false;
  for (let guard = 0; guard < 160 && !reacted; guard++) {
    view = await h.resolveHarvest(send, view);
    const owner = h.player(view);
    if (owner.supply.grain > 0) {
      reacted = true;
      break;
    }
    if (view.decision) throw new Error(`unexpected decision: ${view.decision.type}`);
    const available = view.available || [];
    const space = ["day_laborer", "fishing", "forest", "clay_pit"]
      .find(candidate => available.includes(candidate));
    if (!space) break;
    view = await h.play(send, space);
    if (view.decision) throw new Error(`unexpected decision: ${view.decision.type}`);
    if (view.public.finished || view.public.round > 9) break;
  }
  assert.ok(reacted, "D160 owner gains grain from another player's family growth");
  const owner = h.player(view);
  assert.ok(owner.supply.grain >= 1);
  assert.ok(view.public.players.slice(1).some(p => p.family > 2));
  await h.syncPage(page);
  assert.equal(await page.evaluate(() => state.public.players[0].supply.grain), owner.supply.grain);
  assert.deepEqual(errors, []);
});
