"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {openBrowser, client, definitionMap, makeSet, findSeed} = require("./optional-choice-helpers.cjs");
const {saveReload} = require("./support/verify-batch2.cjs");

const IDLE = ["day_laborer", "fishing", "forest", "clay_pit", "reed_bank"];

test("A084: Silage offers the optional 1 grain for 1 animal type breeding at a harvest-free round end", {
  timeout: 180000,
}, async t => {
  const {page, errors} = await openBrowser(t);
  const ui = client(page);
  const defs = await definitionMap(page);
  const setup = {
    id: "SETUP_BREED", kind: "occupation", cost: [], points: 0,
    effects: [
      {OnPlayPlowField: {fields: 2, adjacent: false, vegetable_only: false}},
      {OnPlayBuildStable: {amount: 2, wood_cost: 0, scope: "any_site"}},
      {OnPlayGainAnimal: {animal: "sheep", amount: 2}},
      {OnPlayGain: {good: "grain", amount: 2}},
    ],
  };
  const cardSet = makeSet([defs.A084, setup], 2);
  await findSeed(ui.api, 2, cardSet, ["A084", "SETUP_BREED"]);
  await ui.reload();

  await ui.openSpace("lessons");
  await page.locator("#occupation").selectOption("SETUP_BREED");
  const prepared = await ui.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(prepared.ok, true, prepared.text);
  assert.equal(prepared.view.public.players[0].farm.filter(c => c.stable).length, 2);

  let view = prepared.view;
  for (let guard = 0; guard < 20 && !(view.legal.includes("meeting_place") && !view.decision); guard++) {
    const space = IDLE.find(id => view.legal.includes(id));
    assert.ok(space, `no setup action at round ${view.public.round}`);
    view = await ui.api("/api/play", {space, detail: "None"});
  }
  await ui.reload();
  await ui.openSpace("meeting_place");
  await page.locator("#minor").selectOption("A084");
  const played = await ui.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(played.ok, true, played.text);
  assert.ok(played.view.public.players[0].played_cards.includes("A084"));
  const round = played.view.public.round;
  const grainBefore = played.view.public.players[0].supply.grain;

  view = played.view;
  for (let guard = 0; guard < 20 && !view.decision && view.public.round === round; guard++) {
    if (view.harvest) {
      view = await ui.api("/api/harvest", {feeding: {priorities: ["stored_food", "grain", "sheep"], preserve_pairs_first: true, extra_crafting: []}});
      continue;
    }
    const space = IDLE.find(id => view.legal.includes(id));
    assert.ok(space, `no round action at round ${view.public.round}`);
    view = await ui.api("/api/play", {space, detail: "None"});
  }
  assert.equal(view.decision?.type, "returning_home_decision", "the optional breeding choice is offered");
  assert.equal(view.decision?.source_card, "A084");
  await ui.reload();
  const option = page.locator("#actions button").filter({hasText: "special_breed_sheep"}).first();
  assert.equal(await option.isVisible(), true, "the Web choice is visible");
  const accepted = await ui.uiPost("/api/decision", () => option.click());
  assert.equal(accepted.ok, true, accepted.text);
  const after = accepted.view.public.players[0];
  assert.equal(after.supply.grain, grainBefore - 1, "accepting pays 1 grain");
  assert.equal(after.pet, "sheep", "accepting breeds one sheep");
  await saveReload({page, api: ui.api, reload: ui.reload}, loaded => {
    assert.equal(loaded.public.players[0].supply.grain, after.supply.grain);
    assert.equal(loaded.public.players[0].pet, "sheep");
  });
  assert.deepEqual(errors, []);
});
