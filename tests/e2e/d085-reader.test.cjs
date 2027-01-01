"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {openBrowser, client} = require("./optional-choice-helpers.cjs");
const {start, playOccupation, drive, idleAction, saveReload} = require("./support/verify-batch2.cjs");
const {setupOccupation} = require("./support/verify.cjs");

// Pool-held: D085 読書家 is implemented and unit-tested, but the shared CardPool
// excludes it from the Web implemented deal pool (the per-card definition is excluded from the band-A deal pool by exact id (verified_band_a_cards) to keep protected seeded deals stable). Without a
// pool entry the card cannot be obtained in the browser, so the Web test
// stays not_run (pool-held).
test("D085: D085 読書家 stays out of the Web implemented deal pool for 2/3/4 players", {
  timeout: 120000,
}, async t => {
  const {page} = await openBrowser(t);
  const ui = client(page);
  for (const players of [2, 3, 4]) {
    const view = await ui.api("/api/new", {players, seed: 1, budget: 1, preset: "implemented"});
    const cardIds = view.card_definitions.map(card => card.id);
    assert.ok(!cardIds.includes("D085"),
      "D085 stays held out of the " + players + "-player implemented pool");
  }
});

// Effect verification through the existing test-only deal (the same
// makeSet/findSeed-style mechanism dealWithCards uses): the printed
// D085 definition is supplied explicitly to a custom card set, so the
// normal implemented pool above stays pool-held and unchanged. The
// human plays five plain setup occupations through the Lessons UI,
// checks that Family Growth with Room is revealed but not legal below
// the six-occupation threshold, then plays D085 itself as the sixth
// occupation and spends the slot: family 2 -> 3 while the physical
// room count stays 2, and the save reloads to the same state. This is
// a non-draft random-hand game (custom set via /api/new), so the
// printed threshold is 6 including D085.
test("D085: test-only deal plays D085 as the 6th occupation and grows into its slot (Web UI)", {
  timeout: 240000,
}, async t => {
  const setupIds = [1, 2, 3, 4, 5].map(i => `E2E_SETUP_D085_${i}`);
  const definitions = {
    D085: {id: "D085", kind: "occupation", cost: [], points: 0, effects: []},
  };
  for (const id of setupIds) definitions[id] = setupOccupation(id, {food: 20});
  const ctx = await start(t, {
    players: 2,
    cardIds: ["D085", ...setupIds],
    definitions,
  });
  const {api, page, errors} = ctx;
  const quiet = v => v.legal.includes("meeting_place") ? ["meeting_place", "None"] : idleAction(v);
  const roomsOf = player => player.farm.filter(cell => cell.tile === "Room").length;

  let view = ctx.view;
  for (const id of setupIds) {
    view = await drive(api, view,
      v => v.legal.includes("lessons") && !v.decision,
      v => idleAction(v));
    view = await playOccupation(ctx, id);
    assert.ok(view.public.players[0].played_cards.includes(id), `${id} played via Lessons UI`);
  }
  assert.equal(view.public.players[0].played_cards.length, 5);
  assert.ok(!view.public.players[0].played_cards.includes("D085"));

  // Below threshold: the growth space is revealed and a Lessons turn is
  // open, but the owner has no residence slot yet.
  view = await drive(api, view,
    v => v.public.revealed.includes("family_growth_with_room") &&
      !v.public.used.includes("family_growth_with_room") &&
      v.legal.includes("lessons") && !v.decision,
    quiet);
  assert.equal(view.public.players[0].family, 2);
  assert.equal(roomsOf(view.public.players[0]), 2);
  assert.ok(!view.legal.includes("family_growth_with_room"),
    "5 occupations: no D085 residence slot, growth not legal");
  assert.ok(!view.public.used.includes("family_growth_with_room"), "not merely occupied by the CPU");
  await ctx.reload();
  // The board deliberately renders physically available spaces for
  // inspection even when the selected detail is not executable. The
  // authoritative browser preview must report that growth is illegal.
  const beforeRejected = (await api("/api/save", {})).save_text;
  await ctx.reload();
  await ctx.openSpace("family_growth_with_room");
  await page.locator("#minor").selectOption("");
  const [previewResponse] = await Promise.all([
    page.waitForResponse(res => new URL(res.url()).pathname === "/api/preview"
      && res.request().method() === "POST"),
    page.locator("#actionPreview").click(),
  ]);
  assert.equal(previewResponse.ok(), true);
  assert.equal((await previewResponse.json()).legal, false);
  await page.waitForFunction(() => document.querySelector("#actionPreviewStatus").textContent
    === "現在の入力では実行できません。");
  await page.locator("#cancel").click();
  const refused = await page.request.post(new URL("/api/play", page.url()).href, {
    data: {space: "family_growth_with_room", detail: "None"},
  });
  assert.equal(refused.ok(), false, "actual growth rejects with no bed at five occupations");
  assert.equal((await api("/api/save", {})).save_text, beforeRejected);

  // D085 itself is the sixth occupation.
  view = await playOccupation(ctx, "D085");
  assert.ok(view.public.players[0].played_cards.includes("D085"));
  assert.equal(view.public.players[0].played_cards.length, 6);
  assert.equal(roomsOf(view.public.players[0]), 2, "the slot never adds a room tile");

  view = await drive(api, view,
    v => v.legal.includes("family_growth_with_room") && !v.decision,
    v => idleAction(v));
  assert.equal(view.public.players[0].family, 2, "slot open, growth not yet taken");
  // The CPU seat may legitimately have grown its own family through
  // its normal policy play by now; D085 must not trigger for it (it
  // never held the card), and our growth placement must not change it.
  const otherFamilyBefore = view.public.players[1].family;
  assert.ok(!view.public.players[1].played_cards.includes("D085"),
    "the other seat never held D085");
  await ctx.reload();
  await ctx.openSpace("family_growth_with_room");
  await page.locator("#minor").selectOption("");
  const [sent, grown] = await Promise.all([
    page.waitForRequest(req => req.method() === "POST" && new URL(req.url()).pathname === "/api/play"),
    ctx.uiPost("/api/play", () => page.locator("#confirm").click()),
  ]);
  assert.equal(grown.ok, true, grown.text);
  const payload = sent.postDataJSON();
  assert.equal(payload.space, "family_growth_with_room");
  assert.equal(payload.detail, "None");
  view = grown.view;
  assert.equal(view.public.players[0].family, 3, "D085 slot houses the newborn");
  assert.equal(roomsOf(view.public.players[0]), 2, "physical rooms unchanged by the slot");
  assert.equal(view.public.players[1].family, otherFamilyBefore,
    "our D085 growth does not change the other seat");

  const committed = (await api("/api/save", {})).save_text;
  await saveReload(ctx, loaded => {
    assert.deepEqual(loaded.public, view.public);
    assert.equal(loaded.public.players[0].family, 3);
    assert.equal(roomsOf(loaded.public.players[0]), 2);
    assert.ok(loaded.public.players[0].played_cards.includes("D085"));
  });
  assert.equal((await api("/api/save", {})).save_text, committed);
  assert.deepEqual(errors, []);
});
