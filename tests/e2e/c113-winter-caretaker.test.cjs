"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {openBrowser, client, definitionMap, makeSet, findSeed} = require("./optional-choice-helpers.cjs");

// C113 冬場の管理人 (Winter Caretaker): "収穫の終わりに、食料ちょうど2を
// 支払って野菜1を購入できる。" The purchase is optional (spec effects[1]
// optional = true). If the owner can pay 2 food at harvest end, the engine
// currently buys the vegetable automatically without offering the choice.
test("C113: harvest end offers the optional 2 food -> 1 vegetable purchase", {
  timeout: 120000,
  todo: "C113 の AfterHarvestOptionalExchange は収穫終了時に食料が2以上あると確認なしで自動購入し（食料-2・野菜+1）、『野菜1を購入できる』の任意選択を Web に出さない",
}, async t => {
  const {page, errors} = await openBrowser(t);
  const {api, uiPost, openSpace, reload} = client(page);
  const defs = await definitionMap(page);
  const setup = {
    id: "SETUP_C113", kind: "occupation", cost: [], points: 0,
    effects: [{OnPlayGain: {good: "food", amount: 20}}],
  };
  const cardSet = makeSet([defs.C113, setup], 2);
  await findSeed(api, 2, cardSet, ["C113", "SETUP_C113"]);
  await reload();

  await openSpace("lessons");
  await page.locator("#occupation").selectOption("SETUP_C113");
  let played = await uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(played.ok, true, played.text);
  let view = played.view;
  for (let guard = 0; guard < 15 && !view.legal.includes("lessons"); guard++) {
    if (view.harvest) { throw new Error("harvest reached before playing C113"); }
    const space = ["day_laborer", "fishing", "forest", "clay_pit", "reed_bank"]
      .find(id => view.legal.includes(id));
    assert.ok(space, `no setup action at round ${view.public.round}: ${view.legal}`);
    view = await api("/api/play", {space, detail: "None"});
  }
  await reload();
  await openSpace("lessons");
  await page.locator("#occupation").selectOption("C113");
  played = await uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(played.ok, true, played.text);
  assert.ok(played.view.public.players[0].played_cards.includes("C113"));
  view = played.view;

  for (let guard = 0; guard < 120 && !view.harvest; guard++) {
    assert.equal(view.decision, null, "no unrelated decision expected before harvest");
    assert.equal(view.public.finished, false, "game finished before the first harvest");
    const space = ["day_laborer", "fishing", "forest", "clay_pit", "reed_bank", "meeting_place", "copse", "grove", "hollow"]
      .find(id => view.legal.includes(id));
    assert.ok(space, `no setup action at round ${view.public.round}: ${view.legal}`);
    view = await api("/api/play", {space, detail: "None"});
  }
  assert.ok(view.harvest, "reached the round-4 harvest");
  const feedingPreview = view.harvest.preview?.players[0]?.supply ?? view.public.players[0].supply;
  await reload();
  await page.waitForFunction(() => state?.harvest?.phase === "feeding" && !busy);
  while (view.harvest) {
    await page.getByRole("button", {name: "収穫の詳細を指定", exact: true}).click();
    const step = await uiPost("/api/harvest", () => page.locator("#confirm").click());
    assert.equal(step.ok, true, step.text);
    view = step.view;
  }
  const owner = view.public.players[0];
  assert.ok(
    view.decision,
    `C113 の任意購入（食料2→野菜1）の選択が Web に表示されない: harvest前 ${JSON.stringify(feedingPreview)} -> harvest後 ${JSON.stringify(owner.supply)}, decision=${JSON.stringify(view.decision)}`,
  );
  assert.deepEqual(errors, []);
});
