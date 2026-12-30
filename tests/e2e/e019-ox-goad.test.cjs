"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {isField} = require("./support/verify.cjs");
const {
  BASE, driveUntil, finishHarvest, playMinor, playOccupation, setupOccupation, start,
} = require("./support/verify-batch11.cjs");

const SETUP = "E2E_SETUP_E019";
const OCC1 = "E2E_OCC1_E019";
const OCC2 = "E2E_OCC2_E019";
const owner = v => v.public.players[0];
const fields = p => p.farm.filter(isField).length;
const QUIET = [
  "forest", "clay_pit", "reed_bank", "hollow", "resource_market",
  "copse", "grove", "day_laborer", "fishing", "grain_seeds",
  "western_quarry", "eastern_quarry", "traveling_players", "farmland",
];

function quietAvoidingCattle(view) {
  const space = QUIET.find(id => view.legal.includes(id));
  if (!space) return null;
  if (space === "farmland") {
    const cell = owner(view).farm.findIndex(item => item.tile === "Empty");
    return cell >= 0 ? ["farmland", {Plow: {cell}}] : null;
  }
  return [space, "None"];
}

function preferFirstAtCattle(view) {
  if (view.legal.includes("meeting_place") && view.public.workers_placed[0] === 0 &&
      view.public.start_player !== 0) {
    return ["meeting_place", "None"];
  }
  return quietAvoidingCattle(view);
}

async function replayExact(ctx, view, check) {
  const raw = (await ctx.api("/api/save", {})).save_text;
  assert.equal(typeof raw, "string");
  const before = JSON.parse(raw);
  assert.ok(before.game.log.integrity_hash);
  const response = await ctx.page.request.post(new URL("/api/load", BASE).href, {
    headers: {"content-type": "application/json"},
    data: raw,
  });
  assert.equal(response.ok(), true, "/api/load failed");
  await ctx.reload();
  const loaded = await response.json();
  assert.deepEqual(loaded.public, view.public);
  if (check) check(loaded);
  const after = JSON.parse((await ctx.api("/api/save", {})).save_text);
  assert.equal(after.game.log.integrity_hash, before.game.log.integrity_hash);
  return loaded;
}

async function useCattleMarketUi(ctx, view) {
  const accumulated = view.public.animal_accumulations.cattle_market;
  assert.ok(accumulated >= 1, "cattle_market must hold accumulated cattle");
  const keepPet = owner(view).pet === null;
  await ctx.reload();
  await ctx.openSpace("cattle_market");
  if (keepPet) await ctx.page.locator("#pet").check();
  await ctx.page.locator("#discard").fill(String(accumulated - (keepPet ? 1 : 0)));
  const used = await ctx.uiPost("/api/play", () => ctx.page.locator("#confirm").click());
  assert.equal(used.ok, true, used.text);
  return used.view;
}

// Real registry E019 牛突き棒 (Ox Goad): cost 1 wood, prereq 3 occupations, 1 VP.
// After each Cattle Market use, the owner may pay 2 food to plow 1 field.
test("E019: Ox Goad enforces 3-occupation prereq and offers decline/accept paid plow in Web UI", {
  timeout: 180000,
}, async t => {
  const definitions = {
    [SETUP]: setupOccupation(SETUP, {wood: 2, food: 36}),
    [OCC1]: setupOccupation(OCC1, {food: 1}),
    [OCC2]: setupOccupation(OCC2, {food: 1}),
  };
  const ctx = await start(t, {
    players: 2,
    cardIds: ["E019", SETUP, OCC1, OCC2],
    definitions,
  });
  const {api, errors, page} = ctx;

  // Occupation 1: E019 must still be rejected atomically (< 3 occupations).
  let view = await playOccupation(ctx, SETUP);
  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && !v.decision && !v.harvest,
    quietAvoidingCattle);
  const snap1 = view.public;
  const reject1 = await page.request.post(new URL("/api/play", BASE).href, {
    data: {space: "meeting_place", detail: {PlayMinor: {card_id: "E019"}}},
  });
  assert.equal(reject1.ok(), false, "E019 must be rejected with 1 occupation");
  await ctx.reload();
  view = await page.evaluate(() => state);
  assert.deepEqual(view.public, snap1, "rejection with 1 occupation must be atomic");
  assert.ok(view.hand.includes("E019"));

  // Occupation 2: still rejected (< 3 occupations).
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && !v.decision && !v.harvest,
    quietAvoidingCattle);
  view = await playOccupation(ctx, OCC1);
  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && !v.decision && !v.harvest,
    quietAvoidingCattle);
  const snap2 = view.public;
  const reject2 = await page.request.post(new URL("/api/play", BASE).href, {
    data: {space: "meeting_place", detail: {PlayMinor: {card_id: "E019"}}},
  });
  assert.equal(reject2.ok(), false, "E019 must be rejected with 2 occupations");
  await ctx.reload();
  view = await page.evaluate(() => state);
  assert.deepEqual(view.public, snap2, "rejection with 2 occupations must be atomic");
  assert.ok(view.hand.includes("E019"));

  // Occupation 3: now E019 is playable for 1 wood and grants 1 printed point.
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && !v.decision && !v.harvest,
    quietAvoidingCattle);
  view = await playOccupation(ctx, OCC2);
  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && !v.decision && !v.harvest,
    quietAvoidingCattle);
  const woodBefore = owner(view).supply.wood;
  const ptsBefore = owner(view).card_points;
  view = await playMinor(ctx, "E019");
  assert.ok(owner(view).played_cards.includes("E019"));
  assert.equal(owner(view).supply.wood, woodBefore - 1, "E019 costs 1 wood");
  assert.equal(owner(view).card_points, ptsBefore + 1, "E019 grants 1 printed point");
  view = await replayExact(ctx, view, loaded => {
    assert.ok(owner(loaded).played_cards.includes("E019"));
  });

  // First Cattle Market use: decline the optional 2-food plow (E019-declined).
  view = await driveUntil(api, view,
    v => v.legal.includes("cattle_market") &&
      (v.public.animal_accumulations?.cattle_market ?? 0) >= 1 &&
      owner(v).supply.food >= 2 &&
      owner(v).farm.some(cell => cell.tile === "Empty") &&
      !v.decision && !v.harvest,
    preferFirstAtCattle, 1200);
  const declineRound = view.public.round;
  const foodBeforeDecline = owner(view).supply.food;
  const fieldsBeforeDecline = fields(owner(view));
  view = await useCattleMarketUi(ctx, view);
  assert.equal(view.decision?.type, "farmland_plow", "E019 must pause for optional plow");
  assert.equal(view.decision.source_card, "E019");
  assert.deepEqual(view.decision.cost, ["food", 2]);
  assert.ok(view.decision.valid_sites.length > 0);
  await ctx.reload();
  await page.waitForFunction(() => state?.decision?.type === "farmland_plow" && !busy);
  assert.match(await page.locator("#notice").textContent(), /食料2/);
  assert.equal(await page.locator("#saveGame").isDisabled(), true,
    "saving must be blocked while E019 decision is pending");
  const declined = await ctx.uiPost("/api/decision",
    () => page.locator("#actions").getByRole("button", {name: "辞退する", exact: true}).click());
  assert.equal(declined.ok, true, declined.text);
  view = declined.view;
  assert.equal(view.decision, null);
  assert.equal(owner(view).supply.food, foodBeforeDecline, "declining pays no food");
  assert.equal(fields(owner(view)), fieldsBeforeDecline, "declining plows no field");
  if (view.harvest) view = await finishHarvest(api, view);
  view = await replayExact(ctx, view);

  // Second Cattle Market use in a later round: accept the 2-food plow (E019-normal / repeat).
  view = await driveUntil(api, view,
    v => v.public.round > declineRound &&
      v.legal.includes("cattle_market") &&
      (v.public.animal_accumulations?.cattle_market ?? 0) >= 1 &&
      owner(v).supply.food >= 2 &&
      owner(v).farm.some(cell => cell.tile === "Empty") &&
      !v.decision && !v.harvest,
    preferFirstAtCattle, 1200);
  const foodBeforeAccept = owner(view).supply.food;
  const fieldsBeforeAccept = fields(owner(view));
  view = await useCattleMarketUi(ctx, view);
  assert.equal(view.decision?.type, "farmland_plow", "E019 must trigger on repeat Cattle Market use");
  assert.equal(view.decision.source_card, "E019");
  assert.deepEqual(view.decision.cost, ["food", 2]);
  const site = view.decision.valid_sites[0];
  await ctx.reload();
  await page.waitForFunction(() => state?.decision?.type === "farmland_plow" && !busy);
  const accepted = await ctx.uiPost("/api/decision",
    () => page.locator("#actions").getByRole("button", {name: `マス${site}に畑`, exact: true}).click());
  assert.equal(accepted.ok, true, accepted.text);
  view = accepted.view;
  assert.equal(view.decision, null);
  assert.equal(owner(view).supply.food, foodBeforeAccept - 2, "accepting pays 2 food");
  assert.equal(fields(owner(view)), fieldsBeforeAccept + 1, "accepting plows 1 field");
  assert.ok(owner(view).farm[site].tile?.Field, "chosen cell became a field");
  if (view.harvest) view = await finishHarvest(api, view);
  await replayExact(ctx, view, loaded => {
    assert.ok(owner(loaded).farm[site].tile?.Field);
    assert.ok(owner(loaded).played_cards.includes("E019"));
  });
  assert.deepEqual(errors, []);
});
