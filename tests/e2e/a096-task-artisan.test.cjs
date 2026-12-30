"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {openBrowser, client, definitionMap, makeSet, findSeed} = require("./optional-choice-helpers.cjs");

test("A096: Task Artisan grants a Minor Improvement action when played", {
  timeout: 120000,
}, async t => {
  const {page} = await openBrowser(t);
  const ui = client(page);
  const defs = await definitionMap(page);
  const cardSet = makeSet([defs.A096, defs.A072], 2);
  await findSeed(ui.api, 2, cardSet, ["A096", "A072"]);
  await ui.reload();
  await ui.openSpace("lessons");
  await page.locator("#occupation").selectOption("A096");
  const played = await ui.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(played.ok, true, played.text);
  assert.equal(played.view.public.players[0].supply.wood, 1);
  assert.equal(played.view.decision?.type, "a096_minor", "A096 must offer the granted Minor Improvement action");
  const options = played.view.decision.options;
  const optionIndex = options.findIndex(label => label.includes("A072"));
  assert.ok(optionIndex >= 0, "the eligible A072 minor improvement is offered");
  const before = played.view.public.players[0].supply;
  const answered = await ui.uiPost("/api/decision", () => page.locator(`#a096Minor_${optionIndex}`).click());
  assert.equal(answered.ok, true, answered.text);
  assert.ok(answered.view.public.players[0].played_cards.includes("A072"),
    "the chosen Minor Improvement is actually played");
  assert.equal(answered.view.public.players[0].supply.wood, before.wood,
    "A072 has no wood cost so A096's gained wood stays in supply");
  assert.equal(answered.view.decision, null);
});
