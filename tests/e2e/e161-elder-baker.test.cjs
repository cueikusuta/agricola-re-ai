"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveQuiet, openHand, playOccupation, richOccupation, start,
} = require("./support/verify-batch25.cjs");
const {loadSaveText} = require("./support/verify-batch2.cjs");

const CARD = "E161", SETUP = "E2E_SETUP_E161";
const owner = view => view.public.players[0];
const ready = (view, space) => !view.decision && !view.harvest &&
  view.public.active_player === 0 && view.public.workers_placed[0] === 0 &&
  view.legal.includes(space);

async function saveAndReplay(ctx, view) {
  const saved = (await ctx.api("/api/save", {})).save_text;
  const restored = await loadSaveText(ctx, saved);
  assert.deepEqual(restored.public, view.public);
  assert.equal((await ctx.api("/api/save", {})).save_text, saved);
  return restored;
}

test("E161: real personal card action gives three grain and permits Stone Oven via Meeting Place", {
  timeout: 300000,
}, async t => {
  const ctx = await start(t, {
    players: 2,
    cardIds: [CARD, SETUP],
    definitions: {[SETUP]: richOccupation(SETUP, [], {food: 30})},
  });
  const {api, page, errors} = ctx;
  let view = await openHand(ctx, SETUP, CARD);
  assert.equal(view.legal.includes("elder_baker"), false);
  view = await playOccupation(ctx, CARD);
  assert.ok(owner(view).played_cards.includes(CARD));

  view = await driveQuiet(api, view, v => ready(v, "elder_baker"));
  const round = view.public.round;
  const grain = owner(view).supply.grain ?? 0;
  await ctx.reload();
  await ctx.openSpace("elder_baker");
  assert.equal(await page.locator("#nothing").inputValue(), "None");
  const [sent, acted] = await Promise.all([
    page.waitForRequest(r => r.method() === "POST" && new URL(r.url()).pathname === "/api/play"),
    ctx.uiPost("/api/play", () => page.locator("#confirm").click()),
  ]);
  assert.equal(acted.ok, true, acted.text);
  assert.equal(sent.postDataJSON().space, "elder_baker");
  assert.equal(sent.postDataJSON().detail, "None");
  view = acted.view;
  assert.equal(view.public.round, round);
  assert.equal(owner(view).supply.grain, grain + 3);
  assert.equal(view.public.workers_placed[0], 1);
  assert.equal(view.legal.includes("elder_baker"), false);
  view = await saveAndReplay(ctx, view);

  view = await driveQuiet(api, view, v => v.public.round > round && ready(v, "elder_baker"));
  assert.ok(view.legal.includes("elder_baker"), "the private space reopens next round");
  view = await driveQuiet(api, view, v => ready(v, "meeting_place") &&
    v.detail_hints?.meeting_place?.improvements?.includes("stone_oven"));
  const choices = view.detail_hints.meeting_place.improvements;
  assert.deepEqual(choices, ["stone_oven"], "this passive permits only Stone Oven");
  for (const [good, cost] of [["clay", 1], ["stone", 3]]) {
    const amount = owner(view).supply[good] ?? 0;
    assert.ok(amount >= cost);
    if (amount > cost) view = await api("/api/free", {
      action: {DiscardGood: {good, quantity: amount - cost}},
    });
    assert.equal(owner(view).supply[good], cost);
  }
  await ctx.reload();
  await ctx.openSpace("meeting_place");
  await page.locator("#buyKind").selectOption("major");
  await page.locator("#d131Major").selectOption("stone_oven");
  await page.locator("#d131Tender").selectOption("0");
  const bought = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(bought.ok, true, bought.text);
  view = bought.view;
  assert.ok(owner(view).improvements.includes("stone_oven"));
  assert.equal(owner(view).supply.clay ?? 0, 0);
  assert.equal(owner(view).supply.stone ?? 0, 0);
  assert.equal(view.public.improvement_market.includes("stone_oven"), false);
  await saveAndReplay(ctx, view);
  assert.deepEqual(errors, []);
});
