"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const h = require("./card-batch3-helpers.cjs");

test("D016: offer a pre-market stable build on Sheep Market and pay 1 wood", {timeout: 60000}, async t => {
  const {page, errors, send} = await h.openPage(t);
  const found = await h.findSeed(send, 2, ["D016"], view => view.hand.includes("D016"));
  let view = await h.startGame(send, 2, found.cardSet, found.seed);
  await h.syncPage(page);

  await h.uiPlay(page, "forest");
  await h.syncPage(page);
  const played = await h.uiPlay(page, "meeting_place", async p => {
    await p.locator("#minor").selectOption("D016");
  });
  assert.deepEqual(played.payload.detail, {PlayMinor: {card_id: "D016"}});
  assert.equal(h.player(played.view).supply.wood, 2);
  assert.equal(h.player(played.view).supply.food, 1);
  await h.syncPage(page);

  const market = await h.uiPlay(page, "sheep_market", async p => {
    await p.locator("#animalStables").fill("1");
    await p.locator("#discard").fill("1");
  });
  assert.equal(market.view.decision?.type, "build_stable_before_space");
  assert.equal(market.view.decision?.source_card, "D016");
  assert.equal(market.view.decision?.wood_cost, 1);
  await page.locator("#notice").waitFor({state: "visible"});
  assert.match(await page.locator("#notice").textContent(), /木製ホエイ桶/);

  const built = await h.uiDecision(page, () => page.locator("#d016Stable_1").click());
  assert.equal(built.view.decision, null);
  const owner = h.player(built.view);
  assert.equal(owner.supply.wood, 1, "1 wood paid for the pre-market stable");
  assert.equal(owner.farm[1].stable, true);
  assert.equal(owner.farm[1].stable_animal, "sheep");
  assert.deepEqual(errors, []);
});
