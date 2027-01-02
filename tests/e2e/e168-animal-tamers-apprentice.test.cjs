"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  animalCount, driveQuiet, openHand, playOccupation, RENOVATE, richOccupation, start,
} = require("./support/verify-batch25.cjs");
const {loadSaveText} = require("./support/verify-batch2.cjs");

const CARD = "E168", SETUP = "E2E_SETUP_E168";
const owner = view => view.public.players[0];
const rooms = view => owner(view).farm.filter(c => c.tile === "Room" || c.tile?.Room !== undefined).length;
const species = ["sheep", "boar", "cattle"];
const counts = view => species.map(a => animalCount(owner(view), a));
const ready = (v, space) => !v.decision && !v.harvest &&
  v.public.active_player === 0 && v.public.workers_placed[0] === 0 && v.legal.includes(space);

async function nextRound(ctx, view) {
  const round = view.public.round;
  const next = await driveQuiet(ctx.api, view, v => v.public.round > round);
  assert.equal(next.public.round, round + 1);
  assert.equal(next.harvest, null);
  return next;
}

async function saveAndReplay(ctx, view) {
  const saved = (await ctx.api("/api/save", {})).save_text;
  const loaded = await loadSaveText(ctx, saved);
  assert.deepEqual(loaded.public, view.public);
  assert.equal((await ctx.api("/api/save", {})).save_text, saved);
  return loaded;
}

async function buildVacantRoom(ctx, view) {
  view = await driveQuiet(ctx.api, view, v =>
    ready(v, "farm_expansion") && (v.detail_hints?.farm_expansion?.room_cells ?? []).length > 0);
  const previous = rooms(view);
  const cell = view.detail_hints.farm_expansion.room_cells[0];
  await ctx.reload();
  await ctx.openSpace("farm_expansion");
  await ctx.page.locator("#rooms").fill(String(cell));
  const built = await ctx.uiPost("/api/play", () => ctx.page.locator("#confirm").click());
  assert.equal(built.ok, true, built.text);
  assert.equal(rooms(built.view), previous + 1);
  assert.equal(owner(built.view).family, owner(view).family);
  return built.view;
}

for (const [house, animal] of [["wood", "sheep"], ["clay", "boar"], ["stone", "cattle"]]) {
  test(`E168: one actual vacant ${house} room yields a ${animal} at the next round`, {
    timeout: 300000,
  }, async t => {
    const ctx = await start(t, {
      players: 2,
      cardIds: [CARD, SETUP],
      definitions: {[SETUP]: richOccupation(SETUP, [], {food: 30})},
    });
    const {api, errors} = ctx;
    let view = await openHand(ctx, SETUP, CARD);
    assert.equal(rooms(view), 2);
    assert.equal(owner(view).family, 2);
    assert.deepEqual(counts(view), [0, 0, 0]);

    if (house === "wood") {
      // Real negative: played with exactly family-size rooms, next round
      // must not grant any animal. Then build a genuine vacant room.
      view = await playOccupation(ctx, CARD);
      assert.ok(owner(view).played_cards.includes(CARD));
      assert.deepEqual(counts(view), [0, 0, 0]);
      view = await nextRound(ctx, view);
      assert.deepEqual(counts(view), [0, 0, 0]);
      view = await saveAndReplay(ctx, view);
    }

    view = await buildVacantRoom(ctx, view);
    assert.equal(rooms(view), owner(view).family + 1);
    assert.deepEqual(counts(view), [0, 0, 0]);

    if (house !== "wood") {
      for (const target of house === "clay" ? ["clay"] : ["clay", "stone"]) {
        view = await driveQuiet(api, view, v => ready(v, "house_redevelopment"));
        view = await api("/api/play", {space: "house_redevelopment", detail: RENOVATE});
        assert.equal(owner(view).house, target);
        assert.equal(rooms(view), owner(view).family + 1);
        assert.deepEqual(counts(view), [0, 0, 0]);
      }
      view = await driveQuiet(api, view, v => ready(v, "lessons") && v.hand.includes(CARD));
      view = await playOccupation(ctx, CARD);
      assert.ok(owner(view).played_cards.includes(CARD));
    }
    assert.equal(owner(view).house, house);
    assert.equal(rooms(view), 3);
    assert.equal(owner(view).family, 2);
    assert.deepEqual(counts(view), [0, 0, 0], "no mid-round grant from building or playing");
    view = await saveAndReplay(ctx, view);

    view = await nextRound(ctx, view);
    assert.deepEqual(counts(view), species.map(s => Number(s === animal)));
    assert.equal(rooms(view), 3);
    assert.equal(owner(view).family, 2);
    // Standard automatic placement into the previously empty house pet slot.
    assert.equal(owner(view).pet, animal);
    await saveAndReplay(ctx, view);
    assert.deepEqual(errors, []);
  });
}
