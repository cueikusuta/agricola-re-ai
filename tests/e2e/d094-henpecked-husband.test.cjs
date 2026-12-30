"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {chromium} = require("playwright-core");
const {
  BASE, advanceUntil, apiFor, dealWithCards, finishHarvestApi, idleAction,
  openSpace, owner, placeWithUi, playOccupationWithUi, reload, setupOccupation, state, uiPost,
} = require("./support/card-batch1.cjs");

const chrome = process.env.AGRICOLA_CHROME_BIN;
const endpoint = route => new URL(route, BASE).href;
const cap = "D094:once_per_round:0";
const actionState = view => view.harvest?.preview ?? view.public;
const rooms = p => p.farm.filter(cell => cell.tile === "Room").length;
const stableCount = p => p.farm.filter(cell => cell.stable).length;
const atWork = v => !v.harvest && !v.decision && v.public.active_player === 0;
const quiet = v => v.legal.includes("meeting_place") ? ["meeting_place", "None"] : idleAction(v);

// The genuine D094 is dealt from the production registry. A transparent,
// normally played test occupation grants materials/food; family, fields,
// person placement, occupancy and the real room/stable costs are never injected.
test("D094 Henpecked Husband: normal Web placements, paid rooms, retrieval and replay", {
  timeout: 600000,
}, async t => {
  const browser = await chromium.launch({
    ...(chrome ? {executablePath: chrome} : {channel: "chrome"}),
    headless: true,
  });
  t.after(() => browser.close());
  const page = await browser.newPage({locale: "ja-JP", viewport: {width: 1280, height: 850}});
  const errors = [];
  page.on("pageerror", error => errors.push(error.message));
  await page.goto(BASE);
  await page.waitForFunction(() => !!state && !busy);
  const api = apiFor(page);
  const setup = setupOccupation("E2E_SETUP_D094", {wood: 20, reed: 12, food: 40});
  let view = (await dealWithCards(api, {
    players: 2, cardIds: ["D094", setup.id], overrides: {[setup.id]: setup},
  })).view;
  const wait = (v, predicate) => advanceUntil(api, v, x => atWork(x) && predicate(x), quiet, 220);
  async function playOcc(v, id) {
    v = await wait(v, x => x.legal.includes("lessons") && x.hand.includes(id));
    await reload(page);
    const answer = await playOccupationWithUi(page, id);
    assert.ok(actionState(answer.view).players[0].played_cards.includes(id));
    return answer.view;
  }
  async function build(v, stable = false) {
    const key = stable ? "stable_cells" : "room_cells";
    const cell = v.detail_hints?.farm_expansion?.[key]?.[0];
    assert.ok(Number.isInteger(cell), "actual legal building site is provided");
    const before = owner(v);
    await reload(page);
    await openSpace(page, "farm_expansion");
    await page.locator(stable ? "#stables" : "#rooms").fill(String(cell));
    const result = await uiPost(page, "/api/play", () => page.locator("#confirm").click());
    assert.equal(result.payload.space, "farm_expansion");
    assert.deepEqual(result.payload.detail.Build.rooms, stable ? [] : [cell]);
    assert.deepEqual(result.payload.detail.Build.stables, stable ? [cell] : []);
    const after = actionState(result.view).players[0];
    assert.equal(rooms(after), rooms(before) + Number(!stable));
    assert.equal(stableCount(after), stableCount(before) + Number(stable));
    assert.equal(after.supply.wood, before.supply.wood - (stable ? 2 : 5));
    assert.equal(after.supply.reed, before.supply.reed - (stable ? 0 : 2));
    return result.view;
  }
  async function load(raw) {
    const response = await page.request.post(endpoint("/api/load"), {
      headers: {"content-type": "application/json"}, data: raw,
    });
    const body = await response.text();
    assert.ok(response.ok(), "canonical load: " + body.slice(0, 300));
    await reload(page);
    return JSON.parse(body);
  }
  async function roundTrip(v) {
    v = await finishHarvestApi(api, v);
    assert.equal(v.decision, null);
    const raw = (await api("/api/save", {})).save_text;
    const saved = JSON.parse(raw);
    assert.ok(saved.game.log.integrity_hash);
    const restored = await load(raw);
    const again = JSON.parse((await api("/api/save", {})).save_text);
    assert.deepEqual(restored.public, v.public);
    assert.deepEqual(again.game.public, saved.game.public);
    assert.equal(again.game.log.integrity_hash, saved.game.log.integrity_hash);
    assert.deepEqual((await state(page)).public, restored.public);
    return restored;
  }
  view = await playOcc(view, setup.id);
  view = await playOcc(view, "D094");
  // Actual room and legal family growth, not a fabricated third person.
  view = await wait(view, v => v.public.workers_placed[0] === 0 && v.legal.includes("farm_expansion"));
  view = await build(view);
  view = await wait(view, v => v.public.workers_placed[0] === 0 && v.legal.includes("family_growth_with_room"));
  await reload(page);
  view = (await placeWithUi(page, "family_growth_with_room")).view;
  view = await wait(view, v => owner(v).family === 3 && v.public.work_quota[0] === 3 &&
    v.public.workers_placed[0] === 0);
  assert.equal(rooms(owner(view)), 3);
  const checkpoint = (await api("/api/save", {})).save_text;

  async function exercise(mode) {
    let v = await load(checkpoint);
    const firstSpace = mode === "meeting" ? "meeting_place" : "forest";
    const ordinal = mode === "first" ? 1 : mode === "third" ? 3 : 2;
    // Other players may legitimately take Farm Expansion between our turns.
    // If so, choose another actual round before testing the card result.
    for (let attempts = 0; attempts < 6; attempts++) {
      v = await wait(v, x => x.public.workers_placed[0] === 0 &&
        x.legal.includes("farm_expansion") && (ordinal === 1 || x.legal.includes(firstSpace)));
      const round = v.public.round;
      assert.equal(v.public.work_quota[0], 3);
      for (let i = 1; i < ordinal; i++) {
        const space = i === 1 ? firstSpace : ["reed_bank", "day_laborer", "fishing", "grain_seeds"]
          .find(s => v.legal.includes(s));
        assert.ok(space && v.legal.includes(space));
        await reload(page);
        v = (await placeWithUi(page, space)).view;
      }
      if (!atWork(v) || v.public.round !== round || !v.legal.includes("farm_expansion")) continue;
      assert.equal(v.public.workers_placed[0], ordinal - 1);
      const before = owner(v);
      v = await build(v, mode === "stable");
      const after = actionState(v);
      if (mode === "recall") {
        assert.equal(after.round, round);
        assert.equal(after.workers_placed[0], 1, "the first person actually returned");
        assert.ok(!after.used_by_player[0].includes(firstSpace), "the returned person's old placement was removed");
        assert.equal(after.card_uses[cap], 1);
        // Replay while the recalled person is still available, then actually
        // place the remaining two persons in this round without another charge.
        v = await roundTrip(v);
        assert.equal(v.public.workers_placed[0], 1);
        assert.equal(v.public.card_uses[cap], 1);
        for (let i = 0; i < 2; i++) {
          assert.equal(v.public.round, round);
          assert.equal(v.public.workers_placed[0], 1 + i, "exactly one normal worker was placed");
          const next = ["day_laborer", "fishing", "grain_seeds", "meeting_place", "clay_pit"]
            .find(s => v.legal.includes(s));
          assert.ok(next, "recalled person has a legal action");
          await reload(page);
          v = (await placeWithUi(page, next)).view;
        }
        assert.ok(v.harvest || v.public.round !== round || v.public.workers_placed[0] === 3,
          "exactly two remaining people were placed");
        assert.equal(actionState(v).players[0].supply.wood, before.supply.wood - 5,
          "re-placement cannot charge the room twice");
      } else if (ordinal < 3) {
        assert.equal(after.round, round);
        assert.equal(after.workers_placed[0], ordinal, "no recall in the negative case");
        if (ordinal === 2) assert.ok(after.used_by_player[0].includes(firstSpace));
        assert.equal(after.card_uses[cap] ?? 0, 0, "no false use of the round latch");
      } else {
        // A spurious recall at the 3rd placement leaves another legal worker
        // in the same work phase; the correct result finishes that person's turn.
        assert.ok(v.harvest || v.public.round !== round ||
          v.public.workers_placed[0] === 3, "third worker must not be recalled");
        if (after.round === round) assert.equal(after.card_uses[cap] ?? 0, 0);
      }
      await roundTrip(v);
      return;
    }
    assert.fail("no playable Farm Expansion sequence in six actual rounds");
  }

  await t.test("2nd room: recall first person, save/load, re-place, pay once", () => exercise("recall"));
  await t.test("2nd stable only: no recall", () => exercise("stable"));
  await t.test("2nd room after Meeting Place: no recall", () => exercise("meeting"));
  await t.test("1st person's room: no recall", () => exercise("first"));
  await t.test("3rd actual person's room: no recall", () => exercise("third"));
  assert.deepEqual(errors, []);
});
