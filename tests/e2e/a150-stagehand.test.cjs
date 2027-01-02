"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {openBrowser, client} = require("./optional-choice-helpers.cjs");
const {
  finishHarvest, loadSaveText, playOccupation, safe, saveReload, start,
} = require("./support/verify-batch7.cjs");

// The printed rule is 4p-only, but the ordinary pool remains held.
// Controlled deals below supply the real definition at game creation.
test("A150: Stagehand remains excluded from the Web implemented deal pool", {
  timeout: 120000,
}, async t => {
  const {page} = await openBrowser(t);
  const ui = client(page);
  for (const players of [2, 3, 4]) {
    const view = await ui.api("/api/new", {players, seed: 1, budget: 1, preset: "implemented"});
    assert.ok(!view.card_definitions.some(card => card.id === "A150"));
  }
});

// Scope: the owner declines, and (from the same saved offer) accepts the
// Build Stables branch through its ordinary decision. The fencing and room
// branches share the same spawned-decision path and are covered by the Rust
// web/engine tests; the last-worker staging is covered there too.
test("A150: Stagehand offers the owner Build Stables when a rival uses Traveling Players", {
  timeout: 240000,
}, async t => {
  const ctx = await start(t, {
    players: 4,
    cardIds: ["A150", "E2E_SETUP_A150"],
    definitions: {
      A150: {id: "A150", kind: "occupation", cost: [], points: 0,
        effects: [{OtherPlayerInterruptCard: {kind: "a150_stagehand"}}]},
      E2E_SETUP_A150: {id:"E2E_SETUP_A150", kind:"occupation", cost:[], points:0,
        effects:[{OnPlayGain:{good:"wood",amount:6}}, {OnPlayGain:{good:"food",amount:30}}]},
    },
  });
  const {api, errors, page} = ctx;
  let view = ctx.view;
  const driveUntil = require("./support/verify-batch7.cjs").driveUntil;
  const quiet = v => {
    const space = ["forest", "clay_pit", "reed_bank", "hollow", "copse", "grove", "day_laborer", "fishing", "grain_seeds", "meeting_place"].find(s => v.legal.includes(s));
    return space ? [space, "None"] : null;
  };
  for (const id of ["E2E_SETUP_A150", "A150"]) {
    view = await driveUntil(api, view, v => v.legal.includes("lessons") && v.public.workers_placed[0] === 0, quiet);
    view = await playOccupation(ctx, id);
  }
  assert.ok(view.public.players[0].played_cards.includes("A150"));

  // Let the CPU seats act until one of them uses Traveling Players. The
  // human keeps taking safe accumulation spaces (never Traveling Players
  // itself, which must not fire the owner's own card).
  let decision = null;
  for (let step = 0; step < 600 && !decision; step++) {
    if (view.decision) {
      assert.equal(view.decision.type, "a150_stagehand");
      if (view.save_blocker) {
        view = await api("/api/decision", {decision_id: view.decision.decision_id, choice: "decline"});
        continue;
      }
      decision = view.decision; break;
    }
    if (view.harvest) { view = await finishHarvest(api, view); continue; }
    if (view.public.finished) break;
    const space = quiet(view)?.[0];
    assert.ok(space, `no legal action at round ${view.public.round}`);
    view = await api("/api/play", {space, detail: "None"});
  }
  assert.ok(decision, "the owner is asked when a rival uses Traveling Players");
  assert.equal(decision.type, "a150_stagehand");
  assert.equal(decision.space, "traveling_players");
  const actor = decision.actor;
  assert.notEqual(actor, 0, "the offer follows another seat's placement");
  assert.ok(decision.options.includes("build_stables"), "the stable branch is offered");

  const ownerWood = view.public.players[0].supply.wood;
  const ownerFarm = view.public.players[0].farm;
  assert.ok(ownerWood >= 2, "the owner can pay the 2 wood for a stable");
  const stableSites = decision.valid_sites ?? ownerFarm.map((cell, i) => cell.stable ? -1 : i).filter(i => i >= 0);

  const saved = await api("/api/save", {});
  await ctx.reload();
  let response = await (async () => {
    const [res] = await Promise.all([
      page.waitForResponse(r => new URL(r.url()).pathname === "/api/decision" && r.request().method() === "POST"),
      page.locator("#a150Choice_decline").click(),
    ]);
    return res;
  })();
  assert.equal(response.ok(), true, await response.text());
  let declined = await response.json();
  assert.equal(declined.public.players[0].supply.wood, ownerWood, "declining keeps the owner's wood");
  assert.equal(
    declined.public.players[0].farm.filter(cell => cell.stable).length,
    ownerFarm.filter(cell => cell.stable).length,
    "declining builds no stable",
  );

  await loadSaveText(ctx, saved.save_text);
  response = await (async () => {
    const [res] = await Promise.all([
      page.waitForResponse(r => new URL(r.url()).pathname === "/api/decision" && r.request().method() === "POST"),
      page.locator("#a150Choice_build_stables").click(),
    ]);
    return res;
  })();
  assert.equal(response.ok(), true, await response.text());
  view = await response.json();
  // Accepting the branch spawns the ordinary Build Stables decision.
  assert.equal(view.decision.type, "build_stable");
  assert.equal(view.decision.source_card, "A150");
  const site = view.decision.valid_sites[0];
  assert.ok(stableSites.length > 0);
  response = await (async () => {
    const [res] = await Promise.all([
      page.waitForResponse(r => new URL(r.url()).pathname === "/api/decision" && r.request().method() === "POST"),
      page.locator(`#buildStable_${site}`).click(),
    ]);
    return res;
  })();
  assert.equal(response.ok(), true, await response.text());
  view = await response.json();
  assert.equal(view.public.players[0].supply.wood, ownerWood - 2, "the owner pays 2 wood for the stable");
  assert.equal(view.public.players[0].farm[site].stable, true, "the stable stands at the chosen cell");
  assert.equal(
    view.public.players[0].farm.filter(cell => cell.stable).length,
    ownerFarm.filter(cell => cell.stable).length + 1,
    "exactly one stable was built",
  );

  await saveReload(ctx, loaded => {
    assert.equal(loaded.public.players[0].supply.wood, ownerWood - 2);
    assert.equal(loaded.public.players[0].farm[site].stable, true);
  });
  assert.deepEqual(errors, []);
});
