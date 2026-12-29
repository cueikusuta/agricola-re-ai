"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {openBrowser, client, definitionMap, makeSet, findSeed} = require("./optional-choice-helpers.cjs");

// C143 石買い付け人 (Stone Buyer): "このカードを出したとき、すぐに石材2ちょうどを
// 食料1を払うことで購入できる。" The purchase is optional (spec effects[0]
// optional = true). Playing the card currently pays 1 food for 2 stone without
// offering the owner a decline choice.
test("C143: playing Stone Buyer offers the optional 1 food -> 2 stone purchase", {
  timeout: 120000,
  todo: "C143 の OnPlayExchangeGain は食料が支払可能だと確認なしに自動交換し（食料-1・石材+2）、辞退の選択肢を出さない。仕様 effects[0] optional=true の『購入できる』に反する",
}, async t => {
  const {page, errors} = await openBrowser(t);
  const {api, uiPost, openSpace, reload} = client(page);
  const defs = await definitionMap(page);
  const cardSet = makeSet([defs.C143], 3);
  await findSeed(api, 3, cardSet, ["C143"]);
  await reload();

  await openSpace("lessons");
  await page.locator("#occupation").selectOption("C143");
  const played = await uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(played.ok, true, played.text);
  const owner = played.view.public.players[0];
  assert.ok(owner.played_cards.includes("C143"));
  assert.ok(
    played.view.decision,
    `C143 の任意購入（食料1→石材2）の選択が Web に表示されない: supply=${JSON.stringify(owner.supply)}, decision=${JSON.stringify(played.view.decision)}`,
  );
  assert.deepEqual(errors, []);
});
