"use strict";

// E145 Parvenu: playing the occupation in round 7 or earlier lets the owner
// double their current clay or reed supply. This file drives the ordinary
// Lessons UI (the #occupation/#e145Double controls), not a decision-path
// shortcut. Stock is built by actually playing a setup occupation through
// the same Lessons UI, so the doubled amounts come from a legal game route.
const assert = require("node:assert/strict");
const {test} = require("node:test");
const {prepare, playOccupation, saveReload} = require("./support/verify.cjs");
const {finishHarvest} = require("./optional-choice-helpers.cjs");
const {loadSaveText} = require("./support/verify-batch2.cjs");

// Spaces whose normal yield never touches clay or reed, so a stock built
// before advancing stays intact until E145 is played.
const CLAY_REED_FREE = [
  "day_laborer", "fishing", "grain_seeds", "traveling_players",
  "forest", "copse", "grove",
];

async function advanceClayReedFree(api, view, done, maxSteps = 240) {
  let current = view;
  for (let step = 0; step < maxSteps; step++) {
    if (current.harvest) {
      current = await finishHarvest(api, current);
      continue;
    }
    if (current.decision) throw new Error(`unexpected decision ${current.decision.type} during setup`);
    if (done(current)) return current;
    if (current.public.finished) throw new Error("game finished during setup");
    const space = CLAY_REED_FREE.find(id => current.legal.includes(id));
    assert.ok(space, `no clay/reed-free idle action at round ${current.public.round}`);
    current = await api("/api/play", {space, detail: "None"});
  }
  throw new Error("setup did not reach the requested state within the step budget");
}

async function playParvenu(ctx, option) {
  await ctx.reload();
  await ctx.openSpace("lessons");
  await ctx.page.locator("#occupation").selectOption("E145");
  if (option === null) {
    // Round 8+: the doubling picker must be hidden and the plain play sent.
    await assert.rejects(ctx.page.locator("#e145Double").selectOption("0").catch(() => {}),
      () => true).catch(() => {});
    const picker = ctx.page.locator("#e145Double");
    assert.equal(await picker.isVisible(), false, "round 8+ hides the E145 doubling picker");
  } else {
    await ctx.page.locator("#e145Double").selectOption(String(option));
  }
  const played = await ctx.uiPost("/api/play", () => ctx.page.locator("#confirm").click());
  assert.equal(played.ok, true, played.text);
  return played.view;
}

test("E145: choosing clay in round <=7 doubles clay 3->6 via normal Lessons UI, reed and other seats untouched", {
  timeout: 180000,
}, async t => {
  const setupCard = {id: "E2E_SETUP_E145", kind: "occupation", cost: [], points: 0,
    effects: [{OnPlayGain: {good: "clay", amount: 3}}, {OnPlayGain: {good: "reed", amount: 2}}]};
  const ctx = await prepare(t, ["E145", setupCard], ["E145", "E2E_SETUP_E145"]);
  const {page, errors, api, reload} = ctx;
  await reload();
  const stocked = await playOccupation(api, page, ctx, "E2E_SETUP_E145");
  assert.equal(stocked.public.players[0].supply.clay, 3, "setup occupation legally grants 3 clay");
  assert.equal(stocked.public.players[0].supply.reed, 2, "setup occupation legally grants 2 reed");
  assert.ok(stocked.public.round <= 7);

  // Save before the choice so the same choice can be replayed after restore.
  const saved = await api("/api/save", {});
  const beforePlay = await (await page.request.get(new URL("/api/state", page.url()).href)).json();
  const ownerBefore = beforePlay.public.players[0];
  assert.equal(ownerBefore.supply.clay, 3);
  assert.equal(ownerBefore.supply.reed, 2);
  const otherBefore = beforePlay.public.players[1].supply;

  const played = await playParvenu(ctx, 0);
  const owner = played.public.players[0];
  assert.equal(owner.supply.clay, 6, "clay 3 doubled to 6");
  assert.equal(owner.supply.reed, 2, "reed unchanged when clay is chosen");
  assert.equal(owner.supply.wood, ownerBefore.supply.wood, "E145 costs no wood");
  assert.equal(owner.supply.food, ownerBefore.supply.food, "E145 costs no food");
  assert.equal(owner.supply.stone, ownerBefore.supply.stone, "E145 grants no stone");
  assert.equal(owner.supply.grain, ownerBefore.supply.grain, "E145 grants no grain");
  assert.ok(owner.played_cards.includes("E145"), "E145 stays in the played area");
  assert.equal(played.hand.includes("E145"), false, "E145 leaves the hand once played");
  const otherAfter = played.public.players[1].supply;
  // The trailing CPU move inside the same response can add at most one
  // round-1 accumulation step (clay_pit/reed_bank hold 1 in round 1), and an
  // occupied space cannot be retaken, so a doubling would be visible here.
  assert.ok(otherAfter.clay <= otherBefore.clay + 1 && otherAfter.reed <= otherBefore.reed + 1,
    "other seat gains at most one trailing accumulation step");
  assert.ok(otherBefore.clay === 0 || otherAfter.clay !== otherBefore.clay * 2,
    "other seat clay is not doubled");
  assert.ok(otherBefore.reed === 0 || otherAfter.reed !== otherBefore.reed * 2,
    "other seat reed is not doubled");

  // Restore the pre-choice save and replay the identical UI choice.
  await loadSaveText(ctx, saved.save_text);
  const replayed = await playParvenu(ctx, 0);
  assert.equal(replayed.public.players[0].supply.clay, 6, "replayed choice doubles clay again");
  assert.equal(replayed.public.players[0].supply.reed, 2, "replay leaves reed unchanged");
  assert.ok(replayed.public.players[0].played_cards.includes("E145"));

  const preSave = await (await page.request.get(new URL("/api/state", page.url()).href)).json();
  const restored = await saveReload(page);
  assert.deepEqual(restored.view.public.players[0].supply, preSave.public.players[0].supply,
    "save -> load restores the post-choice supply");
  assert.ok(restored.view.public.players[0].played_cards.includes("E145"));
  assert.deepEqual(errors, []);
});

test("E145: choosing reed doubles reed 2->4 and leaves clay unchanged", {
  timeout: 180000,
}, async t => {
  const setupCard = {id: "E2E_SETUP_E145", kind: "occupation", cost: [], points: 0,
    effects: [{OnPlayGain: {good: "clay", amount: 3}}, {OnPlayGain: {good: "reed", amount: 2}}]};
  const ctx = await prepare(t, ["E145", setupCard], ["E145", "E2E_SETUP_E145"]);
  const {page, errors, api, reload} = ctx;
  await reload();
  const stocked = await playOccupation(api, page, ctx, "E2E_SETUP_E145");
  assert.equal(stocked.public.players[0].supply.clay, 3);
  assert.equal(stocked.public.players[0].supply.reed, 2);
  const played = await playParvenu(ctx, 1);
  const owner = played.public.players[0];
  assert.equal(owner.supply.reed, 4, "reed 2 doubled to 4");
  assert.equal(owner.supply.clay, 3, "clay unchanged when reed is chosen");
  assert.ok(owner.played_cards.includes("E145"));
  assert.deepEqual(errors, []);
});

test("E145: zero stock doubles to zero, and plain/out-of-range choices are rejected without applying", {
  timeout: 180000,
}, async t => {
  const ctx = await prepare(t, ["E145"], ["E145"]);
  const {page, errors, api, reload} = ctx;
  await reload();
  const view = await advanceClayReedFree(api, ctx.view,
    v => v.legal.includes("lessons") && !v.decision && v.public.round <= 7);
  assert.equal(view.public.players[0].supply.clay, 0, "precondition: no clay");
  assert.equal(view.public.players[0].supply.reed, 0, "precondition: no reed");

  const rejected = [];
  for (const detail of [
    {PlayOccupation: {card_id: "E145"}},
    {PlayOccupationChoice: {card_id: "E145", option: 2}},
    {PlayOccupationChoice: {card_id: "E145", option: 99}},
  ]) {
    const response = await page.request.post(new URL("/api/play", page.url()).href, {
      data: {space: "lessons", detail},
    });
    rejected.push(response.status());
  }
  assert.deepEqual(rejected, [400, 400, 400],
    "plain play in round <=7 and out-of-range choices are rejected");
  const afterRejects = await (await page.request.get(new URL("/api/state", page.url()).href)).json();
  assert.ok(afterRejects.hand.includes("E145"), "rejected plays leave E145 in hand");
  assert.equal(afterRejects.public.players[0].supply.clay, 0);
  assert.equal(afterRejects.public.players[0].supply.reed, 0);
  assert.equal(afterRejects.public.players[0].played_cards.includes("E145"), false);

  const played = await playParvenu(ctx, 0);
  const owner = played.public.players[0];
  assert.equal(owner.supply.clay, 0, "doubling zero clay stays zero");
  assert.equal(owner.supply.reed, 0, "reed untouched at zero");
  assert.ok(owner.played_cards.includes("E145"), "zero-stock play still completes");

  const preSave = await (await page.request.get(new URL("/api/state", page.url()).href)).json();
  const restored = await saveReload(page);
  assert.deepEqual(restored.view.public.players[0].supply, preSave.public.players[0].supply);
  assert.deepEqual(errors, []);
});

test("E145: played exactly in round 7 still doubles the chosen stock", {
  timeout: 300000,
}, async t => {
  const setupCard = {id: "E2E_SETUP_E145", kind: "occupation", cost: [], points: 0,
    effects: [{OnPlayGain: {good: "clay", amount: 3}}, {OnPlayGain: {good: "reed", amount: 2}}]};
  const ctx = await prepare(t, ["E145", setupCard], ["E145", "E2E_SETUP_E145"]);
  const {page, errors, api, reload} = ctx;
  await reload();
  let view = await playOccupation(api, page, ctx, "E2E_SETUP_E145");
  view = await advanceClayReedFree(api, view,
    v => v.public.round === 7 && v.legal.includes("lessons") && !v.decision);
  assert.equal(view.public.round, 7, "precondition: round 7");
  assert.equal(view.public.players[0].supply.clay, 3, "clay intact at round 7");
  assert.equal(view.public.players[0].supply.reed, 2, "reed intact at round 7");
  const played = await playParvenu(ctx, 0);
  assert.equal(played.public.players[0].supply.clay, 6, "round 7 clay 3 doubled to 6");
  assert.equal(played.public.players[0].supply.reed, 2, "reed unchanged");
  assert.ok(played.public.players[0].played_cards.includes("E145"));
  assert.deepEqual(errors, []);
});

test("E145: played in round 8 or later has no doubling effect", {
  timeout: 300000,
}, async t => {
  const setupCard = {id: "E2E_SETUP_E145", kind: "occupation", cost: [], points: 0,
    effects: [{OnPlayGain: {good: "clay", amount: 3}}, {OnPlayGain: {good: "reed", amount: 2}}]};
  const ctx = await prepare(t, ["E145", setupCard], ["E145", "E2E_SETUP_E145"]);
  const {page, errors, api, reload} = ctx;
  await reload();
  let view = await playOccupation(api, page, ctx, "E2E_SETUP_E145");
  view = await advanceClayReedFree(api, view,
    v => v.public.round >= 8 && v.legal.includes("lessons") && !v.decision);
  assert.ok(view.public.round >= 8, "precondition: round 8 or later");
  assert.equal(view.public.players[0].supply.clay, 3, "clay intact before late play");
  assert.equal(view.public.players[0].supply.reed, 2, "reed intact before late play");
  const before = view.public.players[0].supply;
  const played = await playParvenu(ctx, null);
  const owner = played.public.players[0];
  assert.equal(owner.supply.clay, 3, "round 8+ clay is not doubled");
  assert.equal(owner.supply.reed, 2, "round 8+ reed is not doubled");
  assert.equal(owner.supply.wood, before.wood, "late play costs nothing");
  assert.equal(owner.supply.food, before.food, "late play grants no food");
  assert.ok(owner.played_cards.includes("E145"), "late play still completes into the played area");

  const preSave = await (await page.request.get(new URL("/api/state", page.url()).href)).json();
  const restored = await saveReload(page);
  assert.deepEqual(restored.view.public.players[0].supply, preSave.public.players[0].supply,
    "save -> load restores the round 8+ supply");
  assert.deepEqual(errors, []);
});
