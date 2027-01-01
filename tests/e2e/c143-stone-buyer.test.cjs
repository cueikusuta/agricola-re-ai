"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {openBrowser, client, definitionMap, makeSet, findSeed} = require("./optional-choice-helpers.cjs");

test("C143: accept or decline the on-play purchase of 2 stone for 1 food", {
  timeout: 120000,
}, async t => {
  const {page, errors} = await openBrowser(t);
  const {api, uiPost, openSpace, reload} = client(page);
  const defs = await definitionMap(page);
  const cardSet = makeSet([defs.C143], 3);
  for (const accept of [false, true]) {
    await findSeed(api, 3, cardSet, ["C143"]);
    await reload();
    await openSpace("lessons");
    await page.locator("#occupation").selectOption("C143");
    const played = await uiPost("/api/play", () => page.locator("#confirm").click());
    assert.equal(played.ok, true, played.text);
    assert.equal(played.view.decision?.type, "spend_resource");
    assert.equal(played.view.decision.source_card, "C143");
    const before = played.view.public.players[0].supply;
    const choice = accept ? "#spendResourceOption_0" : "#spendResourceDecline";
    const result = await uiPost("/api/decision", () => page.locator(choice).click());
    assert.equal(result.ok, true, result.text);
    const owner = result.view.public.players[0];
    assert.ok(owner.played_cards.includes("C143"));
    assert.equal(owner.supply.food, before.food - Number(accept));
    assert.equal(owner.supply.stone, before.stone + (accept ? 2 : 0));
  }
  assert.deepEqual(errors, []);
});
