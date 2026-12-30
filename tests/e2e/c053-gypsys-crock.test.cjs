"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const h = require("./card-batch3-helpers.cjs");

test("C053: gain 1 extra food when cooking 2 vegetables with a fireplace in the browser", {timeout: 120000}, async t => {
  const {page, errors, send} = await h.openPage(t);
  const found = await h.findSeed(send, 2, ["C053"], view => view.hand.includes("C053"));
  let view = await h.resolveHarvest(send, await h.startGame(send, 2, found.cardSet, found.seed));

  let ready = false;
  for (let guard = 0; guard < 90 && !ready; guard++) {
    const owner = h.player(view);
    const supply = owner.supply;
    const available = view.available || [];
    const played = owner.played_cards.includes("C053");
    const hasFireplace = owner.improvements.some(id =>
      id === "fireplace2" || id === "fireplace3");
    if (played && hasFireplace && supply.vegetable >= 2) {
      ready = true;
      break;
    }
    let action = null;
    if (!hasFireplace && supply.clay >= 2 && available.includes("major_improvement")) {
      action = ["major_improvement", {Buy: {improvement: "fireplace2", instant_bake: 0}}];
    } else if (hasFireplace && !played && supply.clay >= 2 && available.includes("meeting_place")) {
      action = ["meeting_place", {PlayMinor: {card_id: "C053"}}];
    } else if (hasFireplace && played && supply.vegetable < 2 && available.includes("vegetable_seeds")) {
      action = ["vegetable_seeds", "None"];
    } else if (!hasFireplace && supply.clay < 2 && available.includes("clay_pit")) {
      action = ["clay_pit", "None"];
    } else if (hasFireplace && !played && supply.clay < 2 && available.includes("clay_pit")) {
      action = ["clay_pit", "None"];
    } else {
      const fallback = ["day_laborer", "fishing", "forest", "clay_pit"]
        .find(space => available.includes(space));
      if (!fallback) break;
      action = [fallback, "None"];
    }
    view = await h.play(send, action[0], action[1]);
    if (view.decision) throw new Error(`unexpected decision: ${view.decision.type}`);
    view = await h.resolveHarvest(send, view);
  }

  assert.ok(ready, "reach a played C053 with a fireplace and 2 vegetables");
  const before = h.player(view).supply;
  assert.equal(before.vegetable, 2);
  await h.syncPage(page);

  await page.locator("#free").click();
  await page.locator("#editor").waitFor({state: "visible"});
  await page.locator("#freeKind").selectOption("ConvertCrop");
  await page.locator("#good").selectOption("vegetable");
  await page.locator("#quantity").fill("2");
  const waiting = page.waitForResponse(response =>
    new URL(response.url()).pathname === "/api/free" && response.request().method() === "POST");
  await page.locator("#confirm").click();
  const response = await waiting;
  const text = await response.text();
  assert.ok(response.ok(), text);
  const payload = response.request().postDataJSON();
  const after = JSON.parse(text);
  assert.deepEqual(payload.action, {ConvertCrop: {good: "vegetable", quantity: 2}});
  const supply = h.player(after).supply;
  assert.equal(supply.vegetable, 0);
  assert.equal(supply.food, before.food + 5, "2 vegetables at fireplace rate 2 (4 food) + 1 C053 food");

  // Preserve the already proven normal browser conversion across the
  // canonical save/event-log replay, including the same-turn batch counter.
  const saved = await send("/api/save", {});
  assert.equal(typeof saved.save_text, "string");
  const original = JSON.parse(saved.save_text);
  assert.ok(original.game.log.integrity_hash);
  await h.syncPage(page);
  const restoredResponse = await page.request.post(h.endpoint("/api/load"), {
    headers: {"content-type": "application/json"},
    data: saved.save_text,
  });
  const restoredText = await restoredResponse.text();
  assert.ok(restoredResponse.ok(), restoredText);
  const restored = JSON.parse(restoredText);
  assert.deepEqual(restored.public, after.public, "reload keeps conversion and its batch count");
  await h.syncPage(page);
  assert.deepEqual(await page.evaluate(() => state.public), restored.public);
  const replayed = JSON.parse((await send("/api/save", {})).save_text);
  assert.equal(replayed.game.log.integrity_hash, original.game.log.integrity_hash);
  assert.deepEqual(replayed.game.public, original.game.public);
  assert.deepEqual(errors, []);
});
