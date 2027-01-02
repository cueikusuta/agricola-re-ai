"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, idle, playMinor, playOccupation, richOccupation, saveReload, start,
} = require("./support/verify-batch24.cjs");

const owner = view => view.public.players[0];
const setupIds = ["E2E_SETUP_E081_A", "E2E_SETUP_E081_B", "E2E_SETUP_E081_C"];

// E081 錬金術師の研究室 (Alchemists Lab): free minor improvement, prerequisite 3
// occupations, 1 printed point. It becomes an action space for all players: the
// user gains 1 of each building resource type already in stock.
test("E081: the card becomes a shared action space paying one of each stocked resource", {
  timeout: 300000,
}, async t => {
  const definitions = Object.fromEntries(setupIds.map(id => [id, richOccupation(id)]));
  const ctx = await start(t, {
    players: 2,
    cardIds: ["E081", ...setupIds],
    definitions,
  });
  const {api, page, errors} = ctx;
  let view = await driveUntil(api, ctx.view,
    v => v.legal.includes("lessons") && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && !v.decision && v.hand.includes(setupIds[0]),
    idle, 400);
  for (const id of setupIds) {
    view = await driveUntil(api, view,
      v => v.legal.includes("lessons") && v.public.active_player === 0 &&
        !v.decision && !v.harvest && v.hand.includes(id),
      idle, 700);
    view = await playOccupation(ctx, id);
  }
  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.active_player === 0 &&
      !v.decision && !v.harvest && v.hand.includes("E081"),
    idle, 700);
  view = await playMinor(ctx, "E081");
  assert.ok(owner(view).played_cards.includes("E081"));
  assert.equal(view.standings.scores[0].categories.cards, 1, "printed 1 point");

  view = await driveUntil(api, view,
    v => v.legal.includes("alchemists_lab") && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && !v.decision && !v.harvest,
    idle, 700);
  // Make one resource type absent through a legal free action, not a
  // state injection. The owner still has other positive building goods.
  const stone = owner(view).supply.stone ?? 0;
  if (stone > 0) view = await api("/api/free", {
    action: {DiscardGood: {good: "stone", quantity: stone}},
  });
  const before = {...owner(view).supply};
  assert.equal(before.stone ?? 0, 0);
  assert.ok((before.wood ?? 0) > 0);
  assert.ok((before.clay ?? 0) > 0);
  assert.ok((before.reed ?? 0) > 0);
  const round = view.public.round;
  const workers = view.public.workers_placed[0];
  await ctx.reload();
  await ctx.openSpace("alchemists_lab");
  assert.equal(await page.locator("#nothing").inputValue(), "None");
  const [sent, acted] = await Promise.all([
    page.waitForRequest(r => r.method() === "POST" && new URL(r.url()).pathname === "/api/play"),
    ctx.uiPost("/api/play", () => page.locator("#confirm").click()),
  ]);
  assert.equal(acted.ok, true, acted.text);
  assert.equal(sent.postDataJSON().space, "alchemists_lab");
  assert.equal(sent.postDataJSON().detail, "None");
  assert.equal(acted.view.public.round, round);
  assert.equal(acted.view.public.workers_placed[0], workers + 1);
  assert.equal(acted.view.legal.includes("alchemists_lab"), false, "occupied until next round");
  const after = owner(acted.view).supply;
  for (const good of ["wood", "clay", "reed", "stone"]) {
    assert.equal(after[good] ?? 0, (before[good] ?? 0) + Number((before[good] ?? 0) > 0), good);
  }
  assert.equal(after.food, before.food, "the owner owes no food toll");
  const saved = (await api("/api/save", {})).save_text;
  const loaded = await saveReload(ctx, restored => {
    assert.ok(restored.public.players[0].played_cards.includes("E081"));
    assert.deepEqual(restored.public, acted.view.public);
  });
  assert.deepEqual(loaded.public, acted.view.public);
  assert.equal((await api("/api/save", {})).save_text, saved);
  assert.deepEqual(errors, []);
});
