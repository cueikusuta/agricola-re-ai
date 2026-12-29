"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {openBrowser, client, definitionMap, makeSet, findSeed, finishHarvest} = require("./optional-choice-helpers.cjs");
const {saveReload} = require("./support/verify-batch2.cjs");

const IDLE_SPACES = [
  "day_laborer", "fishing", "grain_seeds", "clay_pit", "reed_bank",
  "resource_market", "western_quarry", "eastern_quarry", "traveling_players",
  "hollow", "copse", "grove", "forest",
];

function idleAction(view) {
  const space = IDLE_SPACES.find(id => view.legal.includes(id));
  return space ? [space, "None"] : null;
}

async function advanceUntil(api, view, done, maxSteps = 160) {
  let current = view;
  for (let step = 0; step < maxSteps; step++) {
    if (current.harvest) {
      current = await finishHarvest(api, current);
      continue;
    }
    if (current.decision) throw new Error(`unexpected decision ${current.decision.type} during setup`);
    if (done(current)) return current;
    if (current.public.finished) throw new Error("game finished before reaching the requested state");
    const action = idleAction(current);
    assert.ok(action, `no legal idle action at round ${current.public.round}`);
    current = await api("/api/play", {space: action[0], detail: "None"});
  }
  throw new Error("setup did not reach the requested state within the step budget");
}

async function openPotterYardCell(t) {
  const {page, errors} = await openBrowser(t);
  const {api, uiPost, openSpace, reload} = client(page);
  const defs = await definitionMap(page);
  const setup = {
    id: "SETUP_A040", kind: "occupation", cost: [], points: 0,
    effects: [{OnPlayGain: {good: "wood", amount: 4}}, {OnPlayGain: {good: "reed", amount: 4}}],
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
  assert.ok(played.view.public.players[0].farm.some(cell => cell.clay_tokens > 0),
    "A040 marks unused farmyard spaces");

  view = await advanceUntil(api, played.view, v => v.legal.includes("farmland"));
  assert.ok(view.legal.includes("farmland"), "Farmland is offered in a later round");
  const cell = view.public.players[0].farm.findIndex(item => item.clay_tokens > 0);
  assert.ok(cell >= 0, "a clay-marked cell is available");
  const markersBefore = view.public.players[0].farm.reduce((sum, c) => sum + (c.clay_tokens ?? 0), 0);
  await reload();
  await openSpace("farmland");
  await page.locator("#cell").fill(String(cell));
  const plowed = await uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(plowed.ok, true, plowed.text);
  return {page, errors, api, uiPost, reload, plowed, cell, markersBefore, before: view.public.players[0]};
}

test("A040: Potter's Yard clay can be exchanged for 2 food when the marked space is used", {
  timeout: 180000,
}, async t => {
  const {page, errors, api, uiPost, reload, plowed, cell, markersBefore, before} = await openPotterYardCell(t);
  assert.equal(plowed.view.decision?.type, "spend_resource", "the optional exchange is offered");
  assert.equal(plowed.view.decision?.source_card, "A040");
  const accepted = await uiPost("/api/decision", () => page.locator("#spendResourceOption_0").click());
  assert.equal(accepted.ok, true, accepted.text);
  const after = accepted.view.public.players[0];
  assert.equal(after.farm[cell].clay_tokens ?? 0, 0, "the plowed cell's clay marker was taken");
  assert.equal(after.farm.reduce((sum, c) => sum + (c.clay_tokens ?? 0), 0), markersBefore - 1,
    "only the used cell's clay marker left the farm");
  assert.equal(after.supply.food, before.supply.food + 2, "1 clay is exchanged for 2 food");
  assert.equal(after.supply.clay, before.supply.clay, "no clay stays in the supply after the exchange");
  await saveReload({page, api, reload}, loaded => {
    assert.equal(loaded.public.players[0].supply.food, after.supply.food);
    assert.equal(loaded.public.players[0].farm.reduce((sum, c) => sum + (c.clay_tokens ?? 0), 0), markersBefore - 1);
  });
  assert.deepEqual(errors, []);
});

test("A040: declining the clay exchange keeps 1 clay in the owner's supply", {
  timeout: 180000,
}, async t => {
  const {page, errors, uiPost, plowed, cell, markersBefore, before} = await openPotterYardCell(t);
  assert.equal(plowed.view.decision?.type, "spend_resource");
  const declined = await uiPost("/api/decision", () => page.locator("#spendResourceDecline").click());
  assert.equal(declined.ok, true, declined.text);
  const after = declined.view.public.players[0];
  assert.equal(after.supply.food, before.supply.food, "declining gives no food");
  assert.equal(after.supply.clay, before.supply.clay + 1, "the clay is kept");
  assert.equal(after.farm[cell].clay_tokens ?? 0, 0, "the plowed cell's clay marker was taken");
  assert.equal(after.farm.reduce((sum, c) => sum + (c.clay_tokens ?? 0), 0), markersBefore - 1,
    "only the used cell's clay marker left the farm");
  assert.deepEqual(errors, []);
});
