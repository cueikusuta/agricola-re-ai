"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  BASE, animalCount, driveUntil, finishHarvest, playMinor, playOccupation, setupOccupation, start,
} = require("./support/verify-batch7.cjs");

const SETUP = "E2E_SETUP_E021";
const owner = v => v.public.players[0];
const rooms = p => p.farm.filter(cell => cell.tile === "Room").length;
const sheep = v => animalCount(owner(v), "sheep");
const WISH_SPACES = ["family_growth_with_room", "family_growth_no_room"];
const QUIET = [
  "forest", "clay_pit", "reed_bank", "hollow", "resource_market",
  "copse", "grove", "day_laborer", "fishing", "grain_seeds",
  "western_quarry", "eastern_quarry", "traveling_players", "farmland",
];

function quiet(view) {
  const space = QUIET.find(id => view.legal.includes(id));
  if (!space) return null;
  if (space === "farmland") {
    const fenced = new Set(owner(view).pastures.flatMap(p => p.cells));
    const cell = owner(view).farm.findIndex((item, i) => item.tile === "Empty" && !fenced.has(i));
    return cell >= 0 ? ["farmland", {Plow: {cell}}] : null;
  }
  return [space, "None"];
}

function preferFirstAtSheep(view) {
  if (view.legal.includes("meeting_place") && view.public.workers_placed[0] === 0 &&
      view.public.start_player !== 0) {
    return ["meeting_place", "None"];
  }
  return quiet(view);
}

async function replayExact(ctx, view, check) {
  const raw = (await ctx.api("/api/save", {})).save_text;
  assert.equal(typeof raw, "string");
  const before = JSON.parse(raw);
  assert.ok(before.game.log.integrity_hash);
  const response = await ctx.page.request.post(new URL("/api/load", BASE).href, {
    headers: {"content-type": "application/json"},
    data: raw,
  });
  assert.equal(response.ok(), true, "/api/load failed");
  await ctx.reload();
  const loaded = await response.json();
  assert.deepEqual(loaded.public, view.public);
  if (check) check(loaded);
  const after = JSON.parse((await ctx.api("/api/save", {})).save_text);
  assert.equal(after.game.log.integrity_hash, before.game.log.integrity_hash);
  return loaded;
}

// Real registry E021 羊皮の絨毯 (Sheep Rug): prereq 4 sheep, cost 1 sheep, 1 VP.
// Allows entering Wish for Children spaces occupied by another player, but not
// unrelated spaces or spaces occupied by the owner.
test("E021: Sheep Rug enforces 4-sheep prereq, pays 1 sheep, and shares other-occupied Wish space", {
  timeout: 180000,
}, async t => {
  const ctx = await start(t, {
    players: 2,
    cardIds: ["E021", SETUP],
    definitions: {[SETUP]: setupOccupation(SETUP, {wood: 18, reed: 6, food: 40})},
  });
  const {api, errors, page} = ctx;

  let view = await playOccupation(ctx, SETUP);

  // Fence a 4-cell pasture (holds 8 sheep) and build 1 extra room (3 rooms total).
  view = await driveUntil(api, view,
    v => v.legal.includes("fencing") && !v.decision && !v.harvest,
    quiet);
  await ctx.reload();
  await ctx.openSpace("fencing");
  await page.locator("#pastures").fill("1,2,6,7");
  const fenced = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(fenced.ok, true, fenced.text);
  view = fenced.view;
  assert.equal(owner(view).pastures[0].cells.length, 4);

  view = await driveUntil(api, view,
    v => v.legal.includes("farm_expansion") &&
      (v.detail_hints?.farm_expansion?.room_cells ?? []).length > 0 &&
      !v.decision && !v.harvest,
    quiet);
  const roomCell = view.detail_hints.farm_expansion.room_cells[0];
  await ctx.reload();
  await ctx.openSpace("farm_expansion");
  await page.locator("#rooms").fill(String(roomCell));
  const built = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(built.ok, true, built.text);
  view = built.view;
  assert.equal(rooms(owner(view)), 3);

  // Collect sheep via sheep_market, stopping at exactly 3 first (E021-prereq-rejected).
  async function takeSheepToCap(cap) {
    while (sheep(view) < cap) {
      view = await driveUntil(api, view,
        v => v.legal.includes("sheep_market") &&
          (v.public.animal_accumulations?.sheep_market ?? 0) >= 1 &&
          !v.decision && !v.harvest,
        preferFirstAtSheep, 1200);
      const pile = view.public.animal_accumulations.sheep_market;
      const keep = Math.min(pile, cap - sheep(view));
      await ctx.reload();
      await ctx.openSpace("sheep_market");
      await page.locator("#animalPastures").fill(`${owner(view).pastures[0].id}:${keep}`);
      await page.locator("#discard").fill(String(pile - keep));
      const taken = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
      assert.equal(taken.ok, true, taken.text);
      view = taken.view;
    }
  }

  await takeSheepToCap(3);
  assert.equal(sheep(view), 3);
  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && !v.decision && !v.harvest,
    quiet);
  const snapRejected = view.public;
  const rejected = await page.request.post(new URL("/api/play", BASE).href, {
    data: {space: "meeting_place", detail: {PlayMinor: {card_id: "E021"}}},
  });
  assert.equal(rejected.ok(), false, "E021 must be rejected with only 3 sheep");
  await ctx.reload();
  view = await page.evaluate(() => state);
  assert.deepEqual(view.public, snapRejected, "3-sheep rejection must be atomic");
  assert.ok(view.hand.includes("E021"));

  // Collect a 4th sheep, then play E021 through the Web UI (E021-prereq-and-cost-ok).
  await takeSheepToCap(4);
  assert.equal(sheep(view), 4);
  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && !v.decision && !v.harvest,
    quiet);
  const ptsBefore = owner(view).card_points;
  view = await playMinor(ctx, "E021");
  assert.ok(owner(view).played_cards.includes("E021"));
  assert.equal(sheep(view), 3, "E021 costs 1 sheep");
  assert.equal(owner(view).card_points, ptsBefore + 1, "E021 grants 1 printed point");
  view = await replayExact(ctx, view, loaded => {
    assert.ok(owner(loaded).played_cards.includes("E021"));
    assert.equal(sheep(loaded), 3);
  });

  // Wait for CPU to occupy either Wish for Children space (do not take meeting_place
  // so CPU gets opportunities to occupy a Wish space first).
  let wishSpace = null;
  let otherOccupiedChecked = false;
  for (let step = 0; step < 600 && !wishSpace; step++) {
    if (view.harvest) { view = await finishHarvest(api, view); continue; }
    if (view.decision) throw new Error(`unexpected decision ${view.decision.type}`);
    if (view.public.finished) break;

    if (!otherOccupiedChecked) {
      const other = QUIET.find(id =>
        view.public.used.includes(id) &&
        view.public.space_occupant_owner[id] !== undefined &&
        view.public.space_occupant_owner[id] !== 0);
      if (other) {
        assert.equal(view.legal.includes(other), false,
          `E021 must not open unrelated occupied space ${other}`);
        const fenced = new Set(owner(view).pastures.flatMap(p => p.cells));
        const plowCell = owner(view).farm.findIndex((item, i) => item.tile === "Empty" && !fenced.has(i));
        const badOther = await page.request.post(new URL("/api/play", BASE).href, {
          data: {space: other, detail: other === "farmland" ? {Plow: {cell: plowCell}} : "None"},
        });
        assert.equal(badOther.ok(), false, `unrelated occupied space ${other} must be rejected`);
        otherOccupiedChecked = true;
      }
    }

    const shared = WISH_SPACES.find(id =>
      view.legal.includes(id) &&
      view.public.used.includes(id) &&
      view.public.space_occupant_owner[id] !== undefined &&
      view.public.space_occupant_owner[id] !== 0);
    if (shared) {
      wishSpace = shared;
      break;
    }

    const action = quiet(view);
    assert.ok(action, `no quiet action at round ${view.public.round}`);
    view = await api("/api/play", {space: action[0], detail: action[1]});
  }
  assert.ok(otherOccupiedChecked, "verified unrelated CPU-occupied space stays blocked");
  assert.ok(wishSpace, "CPU occupied a Wish for Children space shareable via E021");

  const familyBefore = owner(view).family;
  assert.equal(view.available.includes(wishSpace), true,
    "Web action board must expose the shared Wish for Children space");
  await ctx.reload();
  await ctx.openSpace(wishSpace);
  const entered = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(entered.ok, true, entered.text);
  view = entered.view;
  assert.equal(view.decision, null);
  assert.equal(owner(view).family, familyBefore + 1,
    "E021 grants family growth on the other-player-occupied Wish space");

  // If the owner still has a worker left in the same round, verify own-person re-entry is rejected.
  if (!view.harvest && !view.public.finished &&
      view.public.active_player === 0 &&
      view.public.workers_placed[0] < view.public.work_quota[0]) {
    assert.equal(view.legal.includes(wishSpace), false,
      "E021 must not allow re-entering a Wish space occupied by the owner");
    const badOwn = await page.request.post(new URL("/api/play", BASE).href, {
      data: {space: wishSpace, detail: "None"},
    });
    assert.equal(badOwn.ok(), false, "owner re-entry into Wish space must be rejected");
  }

  if (view.harvest) view = await finishHarvest(api, view);
  await replayExact(ctx, view, loaded => {
    assert.ok(owner(loaded).played_cards.includes("E021"));
    assert.equal(owner(loaded).family, familyBefore + 1);
  });
  const save = JSON.parse((await api("/api/save", {})).save_text);
  const humanSpaces = save.game.log.events
    .filter(e => e.kind === "work" && e.player === 0)
    .map(e => e.payload?.Work?.action?.space);
  assert.ok(humanSpaces.includes(wishSpace), "saved log records entering the shared Wish space");
  assert.deepEqual(errors, []);
});
