"use strict";
const assert = require("node:assert/strict");
const {test} = require("node:test");
const {driveQuiet, finishHarvest, openHand, playOccupation, richOccupation, start} =
  require("./support/verify-batch25.cjs");
const {loadSaveText} = require("./support/verify-batch2.cjs");

const CARD = "E154", SETUP = "E2E_SETUP_E154";
const owner = v => v.public.players[0];
const houses = v => v.public.players.map(p => p.house);
const rooms = p => p.farm.filter(c => c.tile === "Room").length;
const ready = (v, space) => !v.decision && !v.harvest &&
  v.public.active_player === 0 && v.public.workers_placed[0] === 0 && v.legal.includes(space);
function score(v) {
  const score = v.standings.scores[0];
  // E154 is a table-wide comparison. standings_with_cards keeps these
  // points in cross_player_card_bonus (omitted at zero), not card_bonus.
  assert.equal(score.categories.card_bonus ?? 0, 0, "E154 must not be counted twice");
  assert.equal(Object.values(score.categories).reduce((sum, n) => sum + n, 0), score.total,
    "the displayed total contains the cross-player award");
  return score.categories.cross_player_card_bonus ?? 0;
}
const expectedBonus = v => owner(v).house === "stone" ?
  houses(v).filter(h => h === "wood" || h === "clay").length : 0;

test("E154: legitimate clay then stone renovations, food and end scoring with canonical replay", {
  timeout: 360000,
}, async t => {
  const ctx = await start(t, {
    players: 2, cardIds: [CARD, SETUP],
    definitions: {[SETUP]: richOccupation(SETUP, [], {food: 30})},
  });
  const {api, errors} = ctx;
  let v = await openHand(ctx, SETUP, CARD);
  v = await playOccupation(ctx, CARD);
  assert.ok((v.harvest?.preview ?? v.public).players[0].played_cards.includes(CARD));
  v = await finishHarvest(api, v);
  assert.equal(owner(v).house, "wood");
  assert.equal(score(v), 0);

  async function replay() {
    const saved = (await api("/api/save", {})).save_text;
    const loaded = await loadSaveText(ctx, saved);
    assert.deepEqual(loaded.public, v.public);
    assert.deepEqual(loaded.standings, v.standings);
    assert.equal((await api("/api/save", {})).save_text, saved);
    v = loaded;
  }

  async function renovate(material, next) {
    v = await driveQuiet(api, v, x => ready(x, "house_redevelopment"));
    const before = {...owner(v).supply};
    const oldHouses = houses(v);
    const n = rooms(owner(v));
    assert.equal(n, 2);
    await ctx.reload();
    await ctx.openSpace("house_redevelopment");
    await ctx.page.locator("#buy").selectOption("");
    const [sent, result] = await Promise.all([
      ctx.page.waitForRequest(r => r.method() === "POST" && new URL(r.url()).pathname === "/api/play"),
      ctx.uiPost("/api/play", () => ctx.page.locator("#confirm").click()),
    ]);
    assert.equal(result.ok, true, result.text);
    assert.equal(sent.postDataJSON().space, "house_redevelopment");
    v = result.view;
    assert.equal(v.harvest, null, "first worker renovation is committed before harvest");
    assert.equal(owner(v).house, next);
    assert.equal(owner(v).supply[material], before[material] - n);
    assert.equal(owner(v).supply.reed, before.reed - 1);
    // The same normal Web request can place CPU workers. Count any actual
    // opponent house transition in this interval; do not assume CPU is idle.
    const otherRenovations = houses(v).slice(1).filter((h, i) => h !== oldHouses[i + 1]).length;
    assert.equal(owner(v).supply.food, before.food + (next === "stone" ? 2 * (1 + otherRenovations) : 0));
    assert.equal(score(v), expectedBonus(v));
    t.diagnostic("renovation " + oldHouses.join("/") + " -> " + houses(v).join("/") +
      "; food " + before.food + " -> " + owner(v).supply.food);
    await replay();
  }

  await renovate("clay", "clay");
  assert.equal(score(v), 0, "clay owner cannot score");
  await renovate("stone", "stone");

  // Drive the actual complete game, never change a house or family via a fixture.
  // Test the visible standings with the real opponents' final houses rather than
  // assuming the CPU must remain in its starting house.
  v = await driveQuiet(api, v, x => x.public.finished);
  assert.equal(v.public.finished, true);
  assert.equal(owner(v).house, "stone");
  assert.equal(score(v), expectedBonus(v));
  t.diagnostic("end scoring houses " + houses(v).join("/") + "; bonus " + score(v));
  await replay();
  assert.deepEqual(errors, []);
});
