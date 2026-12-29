"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {openBrowser, client, definitionMap, makeSet, findSeed} = require("./optional-choice-helpers.cjs");

// A086 調教師 (Animal Tamer): "このカードを出したときすぐに木材1か小麦1を得る。"
// The printed play gives 1 wood or 1 grain, and the spec records that on-play
// choice as optional (effects[0].optional = true). The browser play currently
// neither offers the choice nor grants either good.
test("A086: playing Animal Tamer offers the wood/grain choice instead of resolving silently", {
  timeout: 120000,
  todo: "A086 の OnPlayGainChoice は条件評価 (on_play_condition_holds) が false で発火せず、出した時に木材1/小麦1の選択も付与も起きない。仕様 effects[0] optional=true の『木材1か小麦1』に反する",
}, async t => {
  const {page, errors} = await openBrowser(t);
  const {api, uiPost, openSpace, reload} = client(page);
  const defs = await definitionMap(page);
  const cardSet = makeSet([defs.A086], 2);
  await findSeed(api, 2, cardSet, ["A086"]);
  await reload();

  await openSpace("lessons");
  await page.locator("#occupation").selectOption("A086");
  const played = await uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(played.ok, true, played.text);
  assert.ok(played.view.public.players[0].played_cards.includes("A086"));
  assert.ok(
    played.view.decision,
    `A086 の任意選択（木材1か小麦1）が Web に表示されない: supply=${JSON.stringify(played.view.public.players[0].supply)}, decision=${JSON.stringify(played.view.decision)}`,
  );
  assert.deepEqual(errors, []);
});
