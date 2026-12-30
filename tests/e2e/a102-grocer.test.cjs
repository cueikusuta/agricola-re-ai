"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {openBrowser, client, definitionMap, makeSet, findSeed} = require("./optional-choice-helpers.cjs");

// Known gap: A102 loads a bottom-to-top pile of 8 goods on the card and lets
// the owner pay 1 food at any time to buy the top good. Web surfaces neither
// the pile nor an anytime action: after the play, free_action_hints has no
// entry for A102 and the public player state carries no card stack.
test("A102: Grocer exposes its anytime 1 food -> top good purchase in the browser", {
  timeout: 120000,
  skip: "A102's card stack and anytime 1-food purchase are not presented by the Web UI",
}, async t => {
  const {page} = await openBrowser(t);
  const ui = client(page);
  const defs = await definitionMap(page);
  const cardSet = makeSet([defs.A102], 2);
  await findSeed(ui.api, 2, cardSet, ["A102"]);
  await ui.reload();
  await ui.openSpace("lessons");
  await page.locator("#occupation").selectOption("A102");
  const played = await ui.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(played.ok, true, played.text);
  assert.ok(played.view.public.players[0].played_cards.includes("A102"));
  const hints = await page.evaluate(() => state.free_action_hints);
  const stack = (hints?.exchanges ?? []).find(item => JSON.stringify(item).includes("A102"));
  assert.ok(stack, "the browser must offer A102's anytime card-stack purchase");
});
