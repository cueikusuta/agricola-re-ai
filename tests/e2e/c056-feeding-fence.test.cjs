"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {openBrowser, client, definitionMap, makeSet, findSeed, finishHarvest} = require("./optional-choice-helpers.cjs");

// C056 給餌柵 (Feed Fence): "厩を建設するたび、ちょうど厩1を木材の代わりに
// レンガ1で建設できる。" The alternate stable cost is the owner's choice
// (spec effects[1] notes "(may) build exactly 1 of them for 1 clay"). With
// wood 0 and clay available, the browser build silently spends the clay.
test("C056: building stables offers the optional clay-for-one-stable alternative", {
  timeout: 120000,
  todo: "C056 の代替費用は木材不足かつレンガありのとき自動適用され（work.rs の has_c056 分岐）、『木材の代わりにレンガ1で建設できる』の任意選択を Web に出さない",
}, async t => {
  const {page, errors} = await openBrowser(t);
  const {api, uiPost, openSpace, reload} = client(page);
  const defs = await definitionMap(page);
  const setup = {
    id: "SETUP_C056", kind: "occupation", cost: [], points: 0,
    effects: [{OnPlayGain: {good: "wood", amount: 1}}, {OnPlayGain: {good: "clay", amount: 2}}],
  };
  const cardSet = makeSet([defs.C056, setup], 2);
  await findSeed(api, 2, cardSet, ["C056", "SETUP_C056"]);
  await reload();

  await openSpace("lessons");
  await page.locator("#occupation").selectOption("SETUP_C056");
  let played = await uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(played.ok, true, played.text);
  let view = played.view;
  if (!view.legal.includes("meeting_place")) {
    const space = ["day_laborer", "fishing", "forest"].find(id => view.legal.includes(id));
    view = await api("/api/play", {space, detail: "None"});
  }
  await reload();
  await openSpace("meeting_place");
  await page.locator("#minor").selectOption("C056");
  played = await uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(played.ok, true, played.text);
  assert.ok(played.view.public.players[0].played_cards.includes("C056"));

  view = played.view;
  for (let guard = 0; guard < 20 && !(view.legal.includes("farm_expansion") && view.public.players[0].played_cards.includes("C056")); guard++) {
    if (view.harvest) { view = await finishHarvest(api, view); continue; }
    assert.equal(view.decision, null, "no unrelated decision expected");
    const space = ["day_laborer", "fishing", "forest", "clay_pit", "reed_bank"]
      .find(id => view.legal.includes(id));
    assert.ok(space, `no setup action at round ${view.public.round}: ${view.legal}`);
    view = await api("/api/play", {space, detail: "None"});
  }
  assert.ok(view.legal.includes("farm_expansion"), "Room/stable build is offered with C056 played");
  const owner = view.public.players[0];
  assert.equal(owner.supply.wood, 0, "wood is exhausted");
  assert.ok(owner.supply.clay >= 1, "clay can pay C056's alternative stable cost");
  const stableCell = view.detail_hints.farm_expansion.stable_cells[0];

  await reload();
  await openSpace("farm_expansion");
  await page.locator("#stables").fill(String(stableCell));
  const built = await uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(built.ok, true, built.text);
  const after = built.view.public.players[0];
  assert.ok(
    built.view.decision,
    `C056 の代替費用（レンガ1で厩1）の選択が Web に表示されない: supply ${JSON.stringify(owner.supply)} -> ${JSON.stringify(after.supply)}, decision=${JSON.stringify(built.view.decision)}`,
  );
  assert.deepEqual(errors, []);
});
