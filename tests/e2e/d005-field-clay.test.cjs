"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, idle, playOccupation, setupOccupation, start,
} = require("./support/verify-batch12.cjs");

const fields = p => p.farm.map((cell, index) => ({index, field: cell.tile?.Field}))
  .filter(x => x.field);
const sown = p => fields(p).filter(x => x.field.crop != null && x.field.remaining > 0);
const SETUP = "E2E_SETUP_D005";

// Real registered D005, ordinary three-player seeded initial deal,
// explicitly played resource setup occupation, actual Plow and Sow actions.
// No crop/hand/resource injection or pass-left state mutation.
test("D005: only planted fields count, paid UI play and canonical left transfer", {timeout: 300000}, async t => {
  const setup = setupOccupation(SETUP, {grain: 2, food: 30});
  const ctx = await start(t, {
    players: 3, cardIds: ["D005", SETUP], definitions: {[SETUP]: setup},
  });
  const {api, page, errors} = ctx;
  let v = await playOccupation(ctx, SETUP);
  const work = x => !x.decision && !x.harvest && x.public.active_player === 0;
  const owner = x => x.public.players[0];
  const wait = (x, predicate) => driveUntil(api, x, y => work(y) && predicate(y), idle, 600);
  const rawSave = async () => (await api("/api/save", {})).save_text;
  const fieldCells = [];
  for (let i = 0; i < 3; i++) {
    v = await wait(v, x => x.legal.includes("farmland") &&
      x.public.workers_placed[0] === 0);
    const cell = v.detail_hints.farmland.plow_cells[0];
    assert.ok(Number.isInteger(cell));
    v = await api("/api/play", {space: "farmland", detail: {Plow: {cell}}});
    fieldCells.push(cell);
    assert.equal(fields(owner(v)).length, i + 1);
  }
  // A plowed-but-unplanted farm is NOT sufficient for the printed prerequisite.
  v = await wait(v, x => x.legal.includes("meeting_place") &&
    x.public.workers_placed[0] === 0 && x.hand.includes("D005"));
  assert.equal(fields(owner(v)).length, 3);
  assert.equal(sown(owner(v)).length, 0);
  const beforeRejected = await rawSave();
  const bad = await page.request.post(new URL("/api/play", page.url()).href, {
    data: {space: "meeting_place", detail: {PlayMinor: {card_id: "D005"}}},
  });
  assert.equal(bad.ok(), false, "empty fields cannot satisfy D005");
  assert.equal(await rawSave(), beforeRejected, "invalid play is atomic");

  v = await wait(v, x => x.legal.includes("grain_utilization") &&
    x.public.workers_placed[0] === 0 && owner(x).supply.grain >= 2);
  v = await api("/api/play", {
    space: "grain_utilization", detail: {SowDetailed: {
      plantings: fieldCells.slice(0, 2).map(cell => ({cell, crop: "grain"})), baking: [],
    }},
  });
  assert.equal(sown(owner(v)).length, 2, "two actual grain fields were planted");
  v = await wait(v, x => x.legal.includes("meeting_place") &&
    x.public.workers_placed[0] === 0 && x.hand.includes("D005") &&
    sown(owner(x)).length === 2 && owner(x).supply.food >= 1);
  const before = owner(v);
  const foodOnMeeting = v.public.accumulations.meeting_place ?? 0;
  assert.equal(fields(before).length, 3, "third empty field must not count");
  assert.equal(sown(before).length, 2);
  await ctx.reload();
  await ctx.openSpace("meeting_place");
  await page.locator("#minor").selectOption("D005");
  const played = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(played.ok, true, played.text);
  v = played.view;
  const after = owner(v);
  assert.equal(after.supply.clay, before.supply.clay + 2, "one clay per planted, not plowed, field");
  // Meeting Place also grants the actual accumulated food independently.
  assert.equal(after.supply.food, before.supply.food + foodOnMeeting - 1,
    "real Meeting Place food receipt minus printed D005 cost 1");
  assert.equal(after.card_points, before.card_points);
  assert.deepEqual(after.farm, before.farm, "playing D005 does not sow or remove fields");
  assert.equal(v.hand.includes("D005"), false);
  assert.equal(after.played_cards.includes("D005"), false);
  assert.equal(v.decision, null);

  const savedRaw = await rawSave();
  const saved = JSON.parse(savedRaw);
  const plays = saved.game.log.events.filter(event =>
    event.kind === "work" &&
    event.payload?.Work?.action?.detail?.PlayMinor?.card_id === "D005");
  assert.ok(plays.length >= 1);
  assert.equal(plays[0].player, 0);
  assert.equal(plays.filter(event => event.player === 0).length, 1);
  if (plays.length === 1) {
    assert.ok(saved.game.cards.hands[1].includes("D005"), "left neighbour received D005");
    assert.ok(!saved.game.cards.hands[2].includes("D005"), "right neighbour did not receive D005");
  } else {
    // If a CPU immediately replays it, the first replay independently proves
    // the receiver seat; do not mistake a subsequent hop for wrong direction.
    assert.equal(plays[1].player, 1, "first replay must be by the left recipient");
  }
  assert.ok(!saved.game.public.players.some(p => p.played_cards.includes("D005")));
  assert.ok(saved.game.log.integrity_hash);
  const waiting = page.waitForResponse(response =>
    new URL(response.url()).pathname === "/api/load" && response.request().method() === "POST");
  await page.locator("#loadGame").setInputFiles({
    name: "d005-verified.json", mimeType: "application/json", buffer: Buffer.from(savedRaw),
  });
  const loadedResponse = await waiting;
  assert.ok(loadedResponse.ok(), await loadedResponse.text());
  const restored = await loadedResponse.json();
  assert.deepEqual(restored.public, v.public);
  assert.deepEqual(restored.hand, v.hand);
  assert.equal(await rawSave(), savedRaw, "normal save/load replays byte-identically");
  assert.deepEqual(errors, []);
});
