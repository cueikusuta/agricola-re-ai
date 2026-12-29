"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {openBrowser, client, definitionMap, makeSet, findSeed} = require("./optional-choice-helpers.cjs");

// E027 貯金箱 (Piggy Bank): "各労働フェイズの終わりに、このカードの上に食料1を
// 置くことができる。" Placing the food is optional (spec effects[0]
// optional = true). The browser currently moves 1 food onto the card with no
// accept/decline choice.
test("E027: piggy bank placement offers the optional food-on-card choice", {
  timeout: 120000,
  todo: "E027 の AfterHarvestPlaceOnCard は optional=true を無視してカード上に食料1を自動追加し、『このカードの上に食料1を置くことができる』の任意選択を Web に出さない",
}, async t => {
  const {page, errors} = await openBrowser(t);
  const {api, uiPost, openSpace, reload} = client(page);
  const defs = await definitionMap(page);
  const setup = {
    id: "SETUP_E027", kind: "occupation", cost: [], points: 0,
    effects: [{OnPlayGain: {good: "food", amount: 10}}],
  };
  const cardSet = makeSet([defs.E027, setup], 2);
  await findSeed(api, 2, cardSet, ["E027", "SETUP_E027"]);
  await reload();

  await openSpace("lessons");
  await page.locator("#occupation").selectOption("SETUP_E027");
  let played = await uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(played.ok, true, played.text);
  let view = played.view;
  if (!view.legal.includes("meeting_place")) {
    const space = ["day_laborer", "fishing", "forest"].find(id => view.legal.includes(id));
    view = await api("/api/play", {space, detail: "None"});
  }
  await reload();
  await openSpace("meeting_place");
  await page.locator("#minor").selectOption("E027");
  played = await uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(played.ok, true, played.text);
  assert.ok(played.view.public.players[0].played_cards.includes("E027"));
  view = played.view;

  for (let guard = 0; guard < 160 && !view.harvest; guard++) {
    assert.equal(view.decision, null, "no unrelated decision expected before harvest");
    assert.equal(view.public.finished, false, "game finished before the first harvest");
    const space = ["day_laborer", "fishing", "forest", "clay_pit", "reed_bank", "meeting_place", "copse", "grove", "hollow", "farmland"]
      .find(id => view.legal.includes(id));
    assert.ok(space, `no setup action at round ${view.public.round}: ${view.legal}`);
    const detail = space === "farmland" ? {Plow: {cell: view.public.players[0].farm.findIndex(c => c.tile === "Empty")}} : "None";
    view = await api("/api/play", {space, detail});
  }
  assert.ok(view.harvest, "reached the round-4 harvest");
  const storedBefore = view.public.card_accumulations?.["0"]?.E027?.food ?? 0;
  const feedingPreview = view.harvest.preview?.players[0]?.supply ?? view.public.players[0].supply;

  await reload();
  await page.waitForFunction(() => state?.harvest?.phase === "feeding" && !busy);
  while (view.harvest) {
    await page.getByRole("button", {name: "収穫の詳細を指定", exact: true}).click();
    const step = await uiPost("/api/harvest", () => page.locator("#confirm").click());
    assert.equal(step.ok, true, step.text);
    view = step.view;
  }
  const storedAfter = view.public.card_accumulations?.["0"]?.E027?.food ?? 0;
  const owner = view.public.players[0];
  assert.ok(
    view.decision,
    `E027 の任意配置（食料1をカード上へ）の選択が Web に表示されない: カードの食料 ${storedBefore} -> ${storedAfter}, supply ${JSON.stringify(feedingPreview)} -> ${JSON.stringify(owner.supply)}, decision=${JSON.stringify(view.decision)}`,
  );
  assert.deepEqual(errors, []);
});
