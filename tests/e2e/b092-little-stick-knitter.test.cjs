"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {openBrowser, client} = require("./optional-choice-helpers.cjs");

// Pool-held: B092 Little Stick Knitter is implemented in the engine
// (implementation_status "tested") but is intentionally excluded from every
// deal pool by the shared CardPool rules, not by a Web-specific defect.
// CardPool excludes its ActionTiming passive from the live allowlist via
// has_unwired_gameplay_effect in src/registry.rs (only B120's Sweep timing
// rule is live). This test pins the pool-held state across all printed
// player counts. Card-specific effects below use a controlled legal deal.
test("B092: Little Stick Knitter is held out of the Web implemented deal pool for 2/3/4 players", {
  timeout: 120000,
}, async t => {
  const {page} = await openBrowser(t);
  const ui = client(page);
  for (const players of [2, 3, 4]) {
    const view = await ui.api("/api/new", {players, seed: 1, budget: 1, preset: "implemented"});
    const ids = view.card_definitions.map(card => card.id);
    assert.ok(!ids.includes("B092"), `B092 stays held out of the ${players}-player implemented pool`);
  }
});


// B092 remains pool-held. The controlled deal uses exactly its production
// ActionTiming rule shape plus the real A130/A137 and a resource-only setup
// occupation. All family members, rooms, placements and receipts are gained
// through legal canonical game actions, never injected into state.
const {setupOccupation} = require("./support/verify.cjs");
const {
  start, playOccupation, idleAction, finishHarvestApi, saveReload, loadSaveText,
} = require("./support/verify-batch2.cjs");
const B092 = "B092";
const SETUP = "E2E_SETUP_B092";
const b092 = {
  id: B092, kind: "occupation", cost: [], points: 0,
  effects: [{Passive: {rule: {action_timing: {
    card_id: B092,
    phase: "on_action_space_use",
    condition: {sheep_market_from_round: 5},
    effect: {grant_action: "family_growth_if_room"},
    optional: false,
  }}}}],
};
const a137 = {
  id: "A137", kind: "occupation", cost: [], points: 0,
  effects: [
    {Prerequisite: {rule: {minimum_players: 3}}},
    {AfterWorkerOptionalTakeOtherAccumulation: {
      sheep_market: "sheep_market", reed_bank: "reed_bank",
    }},
  ],
};
const setup = setupOccupation(SETUP, {wood: 16, reed: 8, food: 30});
const owner = v => v.public.players[0];
const roomCount = p => p.farm.filter(c => c.tile === "Room").length;
const sheepPile = v => v.public.animal_accumulations.sheep_market || 0;
const harvestRounds = new Set([4, 7, 9, 11, 13, 14]);

async function uiAction(ctx, space, prepare) {
  await ctx.reload();
  await ctx.openSpace(space);
  if (prepare) await prepare(ctx.page);
  const result = await ctx.uiPost("/api/play", () => ctx.page.locator("#confirm").click());
  assert.ok(result.ok, result.text);
  return result.view;
}

async function useSheepUi(ctx, view, keepPet) {
  assert.ok(view.legal.includes("sheep_market"));
  const incoming = sheepPile(view);
  assert.ok(incoming >= Number(keepPet));
  return uiAction(ctx, "sheep_market", async page => {
    await page.locator("#pet").setChecked(keepPet);
    await page.locator("#discard").fill(String(incoming - Number(keepPet)));
  });
}

async function newDeal(ctx, ai) {
  return ctx.api("/api/new", {
    players: 3, seed: ctx.seed, budget: 1, card_set: ctx.deal.card_set,
    ...(ai ? {ai} : {}),
  });
}

async function seek(ctx, view, mode, actual) {
  const {api} = ctx;
  const wanted = [SETUP, B092, mode === "reuse" ? "A130" : "A137"];
  const targetRooms = mode === "reuse" ? 5 : 4;
  for (let step = 0; step < 300; step++) {
    if (view.harvest) {
      view = await finishHarvestApi(api, view);
      continue;
    }
    if (view.decision || view.public.finished || view.public.round >= 14) return null;
    const p = owner(view);
    const nextCard = wanted.find(id => !p.played_cards.includes(id));
    if (nextCard && view.hand.includes(nextCard) && view.legal.includes("lessons")) {
      view = actual ? await playOccupation(ctx, nextCard)
        : await api("/api/play", {space: "lessons", detail: {PlayOccupation: {card_id: nextCard}}});
      continue;
    }
    if (p.played_cards.includes(SETUP) && roomCount(p) < targetRooms
        && p.supply.wood >= 5 && p.supply.reed >= 2 && view.legal.includes("farm_expansion")) {
      const cell = view.detail_hints.farm_expansion?.room_cells?.[0];
      if (Number.isInteger(cell)) {
        view = await api("/api/play", {
          space: "farm_expansion", detail: {Build: {rooms: [cell], stables: []}},
        });
        if (view.harvest) view = await finishHarvestApi(api, view);
        assert.equal(roomCount(owner(view)), roomCount(p) + 1);
        assert.equal(owner(view).supply.wood, p.supply.wood - 5);
        assert.equal(owner(view).supply.reed, p.supply.reed - 2);
        continue;
      }
    }
    if (!nextCard && roomCount(p) === targetRooms) {
      if (mode === "reuse" && p.family === 2 && view.legal.includes("family_growth_with_room")) {
        view = actual ? await uiAction(ctx, "family_growth_with_room")
          : await api("/api/play", {space: "family_growth_with_room", detail: "None"});
        if (view.harvest) view = await finishHarvestApi(api, view);
        assert.equal(owner(view).family, 3, "normal family growth supplies the third worker");
        continue;
      }
      if (mode === "reuse" && p.family === 3 && view.public.work_quota[0] === 3
          && view.public.round >= 5 && !harvestRounds.has(view.public.round)
          && view.public.workers_placed[0] === 1 && sheepPile(view) > 0
          && view.legal.includes("sheep_market")) return view;
      if (mode === "pause" && p.family === 2 && view.public.round >= 5
          && view.public.workers_placed[0] === 0 && sheepPile(view) > 0
          && view.public.accumulations.reed_bank > 0
          && view.legal.includes("sheep_market")) return view;
    }
    const idle = idleAction(view, ["reed_bank", "sheep_market"]);
    if (!idle) return null;
    view = await api("/api/play", {space: idle[0], detail: idle[1] ?? "None"});
  }
  return null;
}

async function prepared(t, mode) {
  const ctx = await start(t, {
    players: 3,
    cardIds: [SETUP, B092, mode === "reuse" ? "A130" : "A137"],
    definitions: {[SETUP]: setup, [B092]: b092, A137: a137},
  });
  let chosen;
  let found = false;
  for (const ai of [null, "mcts"]) {
    let v = await newDeal(ctx, ai);
    const target = await seek(ctx, v, mode, false);
    if (target) {
      chosen = ai;
      found = true;
      break;
    }
  }
  assert.ok(found, `a genuine legal ${mode} history must reach the intended Sheep Market turn`);
  t.diagnostic(`B092 ${mode}: seed=${ctx.seed}, ai=${chosen || "default"}`);
  const view = await seek(ctx, await newDeal(ctx, chosen), mode, true);
  assert.ok(view, "the selected ordinary history reproduces");
  return {ctx, view};
}

async function checkSaved(ctx, view) {
  const saved = (await ctx.api("/api/save", {})).save_text;
  await saveReload(ctx, loaded => {
    assert.deepEqual(loaded.public, view.public);
    assert.deepEqual(loaded.decision, view.decision);
  });
  assert.equal((await ctx.api("/api/save", {})).save_text, saved);
}

test("B092: real A130 reuse grows for two distinct same-round Sheep Market placements", {
  timeout: 300000,
}, async t => {
  const {ctx, view: before} = await prepared(t, "reuse");
  const round = before.public.round;
  assert.equal(owner(before).family, 3);
  assert.equal(owner(before).newborns, 0);
  assert.equal(roomCount(owner(before)), 5);
  assert.equal(before.public.workers_placed[0], 1);
  assert.equal(before.public.work_quota[0], 3);
  let view = await useSheepUi(ctx, before, true);
  assert.equal(view.public.round, round);
  assert.equal(owner(view).family, 4);
  assert.equal(owner(view).newborns, 1);
  assert.equal(owner(view).pet, "sheep");
  assert.equal(view.public.workers_placed[0], 2);
  assert.equal(view.public.work_quota[0], 3, "newborn does not act this round");
  assert.equal(sheepPile(view), 0);
  assert.ok(view.legal.includes("sheep_market"), "A130 exposes the same space for worker 3");
  await checkSaved(ctx, view);
  view = await useSheepUi(ctx, view, false);
  assert.equal(owner(view).family, 5, "distinct third worker grows the family again");
  assert.equal(owner(view).pet, "sheep");
  assert.equal(view.decision, null);
  if (view.public.round === round) {
    assert.equal(owner(view).newborns, 2);
    assert.equal(view.public.workers_placed[0], 3);
    assert.equal(view.public.work_quota[0], 3);
  } else {
    assert.equal(view.public.round, round + 1);
    assert.equal(owner(view).newborns, 0);
    assert.equal(view.public.work_quota[0], 5);
  }
  await checkSaved(ctx, view);
  assert.deepEqual(ctx.errors, []);
});

test("B092: owner growth follows actual A137 choice and replays both answers", {
  timeout: 300000,
}, async t => {
  const {ctx, view: before} = await prepared(t, "pause");
  const round = before.public.round;
  const reed = owner(before).supply.reed;
  assert.equal(owner(before).family, 2);
  assert.equal(roomCount(owner(before)), 4);
  const offerView = await useSheepUi(ctx, before, true);
  assert.equal(offerView.decision?.type, "a137_take_other_accumulation");
  assert.equal(offerView.decision.source_card, "A137");
  assert.equal(offerView.decision.other_space, "reed_bank");
  assert.equal(offerView.decision.animal_side, false);
  assert.equal(owner(offerView).family, 2, "growth waits for the earlier owner choice");
  const saved = (await ctx.api("/api/save", {})).save_text;
  for (const accept of [false, true]) {
    const loaded = await loadSaveText(ctx, saved);
    assert.deepEqual(loaded.public, offerView.public);
    assert.deepEqual(loaded.decision, offerView.decision);
    const result = await ctx.uiPost("/api/decision", () =>
      ctx.page.locator(accept ? "#a137TakeAccept" : "#a137TakeDecline").click());
    assert.ok(result.ok, result.text);
    const view = result.view;
    assert.equal(view.public.round, round);
    assert.equal(owner(view).family, 3, "the resumed placement grants exactly one child");
    assert.equal(owner(view).newborns, 1);
    assert.equal(owner(view).pet, "sheep");
    assert.equal(owner(view).supply.reed, reed + Number(accept));
    assert.equal(view.public.workers_placed[0], 1);
    assert.equal(view.public.work_quota[0], 2);
    assert.equal(view.decision, null);
    await checkSaved(ctx, view);
  }
  assert.deepEqual(ctx.errors, []);
});
