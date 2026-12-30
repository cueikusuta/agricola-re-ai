"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {openBrowser, client, definitionMap, makeSet, findSeed} = require("./optional-choice-helpers.cjs");

test("A086: Animal Tamer offers the wood/grain on-play choice instead of resolving silently", {
  timeout: 120000,
}, async t => {
  const {page} = await openBrowser(t);
  const ui = client(page);
  const defs = await definitionMap(page);
  const cardSet = makeSet([defs.A086], 2);
  await findSeed(ui.api, 2, cardSet, ["A086"]);
  await ui.reload();
  await ui.openSpace("lessons");
  await page.locator("#occupation").selectOption("A086");
  const played = await ui.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(played.ok, true, played.text);
  const decision = played.view.decision;
  assert.equal(decision.type, "choose_gain", "A086 must offer the wood/grain on-play choice decision");
  const goods = decision.options.map(option => option.good.toLowerCase());
  assert.ok(goods.includes("wood") && goods.includes("grain"), "both wood and grain must be offered");
  const before = played.view.public.players[0].supply;
  const grainIndex = goods.indexOf("grain");
  const answered = await ui.api("/api/decision", {decision_id: decision.decision_id, gain_index: grainIndex});
  const after = answered.public.players[0].supply;
  assert.equal(after.grain, before.grain + 1, "choosing grain grants one grain");
  assert.equal(after.wood, before.wood, "the unchosen wood option is not granted");
  assert.equal(answered.decision, null);
});
