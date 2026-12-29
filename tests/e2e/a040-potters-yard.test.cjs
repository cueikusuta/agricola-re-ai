"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {openBrowser, client, definitionMap, makeSet, findSeed, finishHarvest} = require("./optional-choice-helpers.cjs");

// A040 陶工の中庭 (Potter's Yard): "そこが使用済みに変わるたびに、置いたレンガを
// 得る。このレンガはすぐに食料2に交換してもよい。" When a farmyard space that
// holds clay is used, the owner first gets the clay and may then exchange it
// for 2 food. The browser currently converts the clay to 2 food automatically
// with no exchange choice.
test("A040: using a clay-marked farmyard space offers the clay -> 2 food exchange", {
  timeout: 120000,
  todo: "A040 は農場スペースを使用した時点で置いたレンガを取得させず自動で食料2へ交換し（take_clay_from_cells/collect_cell_clay）、『すぐに食料2に交換してもよい』の任意選択を Web に出さない",
}, async t => {
  const {page, errors} = await openBrowser(t);
  const {api, uiPost, openSpace, reload} = client(page);
  const defs = await definitionMap(page);
  const setup = {
    id: "SETUP_A040", kind: "occupation", cost: [], points: 0,
    effects: [{OnPlayGain: {good: "wood", amount: 3}}, {OnPlayGain: {good: "reed", amount: 3}}],
  };
  const cardSet = makeSet([defs.A040, setup], 2);
  await findSeed(api, 2, cardSet, ["A040", "SETUP_A040"]);
  await reload();

  await openSpace("lessons");
  await page.locator("#occupation").selectOption("SETUP_A040");
  const prepared = await uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(prepared.ok, true, prepared.text);
  let view = prepared.view;
  if (!view.legal.includes("meeting_place")) {
    const fillerSpace = ["day_laborer", "fishing", "forest"].find(space => view.legal.includes(space));
    view = await api("/api/play", {space: fillerSpace, detail: "None"});
  }
  await reload();
  await openSpace("meeting_place");
  await page.locator("#minor").selectOption("A040");
  const played = await uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(played.ok, true, played.text);
  assert.ok(played.view.public.players[0].played_cards.includes("A040"));
  assert.ok(played.view.public.players[0].farm.some(cell => cell.clay_tokens > 0), "A040 marks unused farmyard spaces");

  view = played.view;
  for (let guard = 0; guard < 20 && !view.legal.includes("farmland"); guard++) {
    if (view.harvest) { view = await finishHarvest(api, view); continue; }
    assert.equal(view.decision, null, "no unrelated decision expected");
    const space = ["day_laborer", "fishing", "forest", "clay_pit", "reed_bank", "meeting_place"]
      .find(id => view.legal.includes(id));
    assert.ok(space, `no setup action at round ${view.public.round}: ${view.legal}`);
    view = await api("/api/play", {space, detail: "None"});
  }
  assert.ok(view.legal.includes("farmland"), "Farmland is offered in the next round");
  const cell = view.public.players[0].farm.findIndex(item => item.clay_tokens > 0);
  assert.ok(cell >= 0, "a clay-marked cell is available");
  const before = view.public.players[0].supply;

  await reload();
  await openSpace("farmland");
  await page.locator("#cell").fill(String(cell));
  const plowed = await uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(plowed.ok, true, plowed.text);
  const owner = plowed.view.public.players[0];
  assert.ok(
    plowed.view.decision,
    `A040 の任意交換（レンガ1→食料2）の選択が Web に表示されない: supply ${JSON.stringify(before)} -> ${JSON.stringify(owner.supply)}, decision=${JSON.stringify(plowed.view.decision)}`,
  );
  assert.deepEqual(errors, []);
});
