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
  assert.ok(played.view.decision, "A086 must offer the wood/grain on-play choice decision");
});
