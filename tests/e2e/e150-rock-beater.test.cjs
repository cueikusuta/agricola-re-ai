"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  BASE, finishHarvestApi, owner, playOccupation, saveReload, start, state,
} = require("./support/verify-batch2.cjs");
const {setupOccupation} = require("./support/verify.cjs");

const RM = "resource_market";
// Seat 0 must never take the Resource Market itself in the monitoring loop:
// an own person would close the space and steal the opponent-occupied window
// that the E150 occupation ignore is supposed to open.
const IDLE_WITHOUT_RM = [
  "clay_pit", "forest", "hollow", "fishing", "day_laborer", "grain_seeds",
  "copse", "grove", "farmland", "reed_bank", "meeting_place",
];
const LESSON_SPACES = ["lessons", "extra_lessons"];

function idleWithoutRM(view) {
  const space = IDLE_WITHOUT_RM.find(id => view.legal.includes(id));
  return space ? [space, "None"] : null;
}

function marketState(view) {
  const occupants = view.public.space_occupants?.[RM] ?? 0;
  const firstOwner = view.public.space_occupant_owner?.[RM];
  return {occupants, firstOwner, opponentOccupied: occupants > 0 && firstOwner !== 0};
}

test("E150: the owner uses an opponent-occupied resource market through the Web UI", {
  timeout: 480000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_E150", {food: 16, reed: 2, stone: 2});
  const ctx = await start(t, {
    players: 4,
    cardIds: ["E150", "E2E_SETUP_E150"],
    definitions: {E2E_SETUP_E150: setup},
  });
  const {api, errors} = ctx;
  // The controlled deal (seat 0 holds E150 + the setup occupation) stays
  // fixed; only the game seed rotates. Every attempt is a full, legal
  // four-player game driven through the engine's canonical web session.
  let settled = null;
  let view = null;

  for (const seed of [ctx.seed, ctx.seed + 1, ctx.seed + 2]) {
    if (settled) break;
    view = await api("/api/new", {players: 4, seed, budget: 1, card_set: ctx.deal.card_set});
    let setupPlayed = false;
    let e150Played = false;
    let selfOccupiedChecked = false;
    let preCardNegativeSeen = false;

    for (let step = 0; step < 320 && !settled; step++) {
      if (view.harvest) {
        view = await finishHarvestApi(api, view);
        continue;
      }
      if (view.decision) {
        throw new Error(`unexpected decision ${view.decision.type} at round ${view.public.round}`);
      }
      if (view.public.finished) break;
      assert.equal(view.public.active_player, 0, "the session returns at the human seat");
      const market = marketState(view);

      if (market.opponentOccupied && !e150Played && !preCardNegativeSeen) {
        assert.ok(!view.legal.includes(RM),
          "before E150 the opponent-occupied market is not a legal choice");
        assert.ok(!view.available.includes(RM),
          "before E150 the Web action board does not offer the occupied market");
        preCardNegativeSeen = true;
      }
      if (market.opponentOccupied && e150Played &&
          view.legal.includes(RM) && view.available.includes(RM)) {
        // The canonical Web path: the owner's legal choice is surfaced for the
        // opponent-occupied market and settles through the UI confirm.
        const before = owner(view).supply;
        const placed0 = view.public.workers_placed[0];
        const occupantsBefore = market.occupants;
        const firstOwnerBefore = market.firstOwner;
        await ctx.reload();
        await ctx.openSpace(RM);
        settled = await ctx.uiPost("/api/play", () => ctx.page.locator("#confirm").click());
        assert.equal(settled.ok, true, settled.text);
        const after = owner(settled.view).supply;
        assert.equal(after.reed, before.reed + 1, "the 4-player market pays 1 reed");
        assert.equal(after.stone, before.stone + 1, "the 4-player market pays 1 stone");
        assert.equal(after.food, before.food + 1, "the market pays its 1 food");
        assert.ok(settled.view.public.used.includes(RM), "the used flag is set");
        assert.equal(settled.view.public.workers_placed[0], placed0 + 1,
          "the owner's placement is counted");
        assert.equal(settled.view.public.space_occupants[RM], occupantsBefore + 1,
          "the opponent's worker is retained next to the owner's person");
        assert.equal(settled.view.public.space_occupant_owner[RM], firstOwnerBefore,
          "the first occupant identity survives the shared use");
        view = settled.view;
        break;
      }
      if (!setupPlayed && view.hand.includes("E2E_SETUP_E150") &&
          LESSON_SPACES.some(space => view.legal.includes(space))) {
        view = await playOccupation(ctx, "E2E_SETUP_E150",
          LESSON_SPACES.find(space => view.legal.includes(space)));
        setupPlayed = true;
        continue;
      }
      if (setupPlayed && !e150Played && view.hand.includes("E150") &&
          LESSON_SPACES.some(space => view.legal.includes(space))) {
        view = await playOccupation(ctx, "E150",
          LESSON_SPACES.find(space => view.legal.includes(space)));
        assert.ok(owner(view).played_cards.includes("E150"));
        assert.equal(owner(view).stone_room_cost_discount, 2,
          "the public state exposes the owner's 2-stone room discount");
        e150Played = true;
        continue;
      }
      if (e150Played && !selfOccupiedChecked && market.occupants === 0 &&
          view.legal.includes(RM)) {
        // Negative: an own person on the market keeps it closed even for the
        // E150 owner (the printed rule covers other players only).
        await ctx.reload();
        await ctx.openSpace(RM);
        const placed = await ctx.uiPost("/api/play", () => ctx.page.locator("#confirm").click());
        assert.equal(placed.ok, true, placed.text);
        assert.ok(!placed.view.legal.includes(RM),
          "the self-occupied market is not legal again for the owner");
        assert.ok(!placed.view.available.includes(RM),
          "the Web board does not offer the self-occupied market");
        selfOccupiedChecked = true;
        view = placed.view;
        continue;
      }
      const action = idleWithoutRM(view);
      assert.ok(action, `no idle setup space at round ${view.public.round}`);
      view = await api("/api/play", {space: action[0], detail: action[1] ?? "None"});
    }
  }

  assert.ok(settled, "an opponent occupied the resource market in a monitored game");
  const saved = await api("/api/save", {});
  const game = JSON.parse(saved.save_text).game;
  const workActions = game.log.events
    .filter(event => event.kind === "work" && event.player === 0)
    .map(event => event.payload?.Work?.action);
  assert.equal(workActions.at(-1)?.space, RM,
    "the last human work action is the market entry through the UI");
  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.used.includes(RM));
    assert.equal(loaded.public.players[0].stone_room_cost_discount, 2);
    assert.ok(loaded.public.players[0].played_cards.includes("E150"));
  });
  assert.deepEqual(errors, []);
});

const RENOVATE_READY = v =>
  v.legal.includes("house_redevelopment") && !v.decision && !v.harvest;
const BUILD_READY = v => v.legal.includes("farm_expansion") && !v.decision && !v.harvest;

async function driveTo(api, view, ready, maxSteps = 240) {
  for (let step = 0; step < maxSteps; step++) {
    if (view.harvest) {
      view = await finishHarvestApi(api, view);
      continue;
    }
    if (view.decision) {
      throw new Error(`unexpected decision ${view.decision.type} at round ${view.public.round}`);
    }
    if (view.public.finished) throw new Error("the game finished before the setup step");
    if (ready(view) && view.public.active_player === 0) return view;
    const action = idleWithoutRM(view);
    assert.ok(action, `no idle setup space at round ${view.public.round}`);
    view = await api("/api/play", {space: action[0], detail: action[1] ?? "None"});
  }
  throw new Error("the setup step did not reach the requested state");
}

async function renovateThroughUi(ctx, view, expectedHouse) {
  await ctx.reload();
  await ctx.openSpace("house_redevelopment");
  const tender = ctx.page.locator("#renovationTender");
  if (await tender.count() && await tender.isVisible() && !(await tender.inputValue())) {
    await tender.selectOption("reed");
  }
  const renovated = await ctx.uiPost("/api/play", () => ctx.page.locator("#confirm").click());
  assert.equal(renovated.ok, true, renovated.text);
  assert.equal(owner(renovated.view).house, expectedHouse, `house must now be ${expectedHouse}`);
  return renovated.view;
}

async function buildableSites(ctx) {
  return ctx.page.evaluate(() => state.detail_hints?.farm_expansion?.room_cells ?? []);
}

async function buildRoomsThroughUi(ctx, count) {
  const {api, page} = ctx;
  await ctx.reload();
  await ctx.openSpace("farm_expansion");
  const sites = await buildableSites(ctx);
  assert.ok(sites.length >= count, `the build UI offers ${sites.length} room sites`);
  const chosen = sites.slice(0, count);
  await page.locator("#rooms").fill(chosen.join(","));
  await page.locator("#rooms").dispatchEvent("input");
  // A player without B145/D015 gets no per-room payment tenders: the editor
  // sends the plain Build detail and the engine settles the ordinary
  // (E150-discounted) cost, asserted through the supply deltas by the caller.
  const before = owner(await state(ctx.page));
  const built = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(built.ok, true, built.text);
  return {view: built.view, stoneBefore: before.supply.stone, reedBefore: before.supply.reed};
}

test("E150: stone rooms cost 2 stone less per room in the real build UI", {
  timeout: 480000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_E150_BUILD", {
    food: 30, reed: 10, stone: 12, clay: 2,
  });
  const ctx = await start(t, {
    players: 4,
    cardIds: ["E150", "E2E_SETUP_E150_BUILD"],
    definitions: {E2E_SETUP_E150_BUILD: setup},
  });
  const {api, errors} = ctx;
  let view = ctx.view;
  view = await playOccupation(ctx, "E2E_SETUP_E150_BUILD", "lessons");
  view = await driveTo(api, view, v => LESSON_SPACES.some(space => v.legal.includes(space)));
  view = await playOccupation(ctx, "E150",
    LESSON_SPACES.find(space => view.legal.includes(space)));
  assert.equal(owner(view).stone_room_cost_discount, 2);

  const rooms = player => player.farm.filter(cell => cell.tile === "Room").length;

  // Wood -> clay -> stone through the real redevelopment UI; the printed
  // renovation costs are untouched by E150: 1 new-house material per room
  // (the initial 2-room hut here) plus 1 reed for the whole renovation.
  view = await driveTo(api, view, RENOVATE_READY);
  const hutRooms = rooms(owner(view));
  assert.ok(hutRooms >= 2, `the hut has ${hutRooms} rooms before renovating`);
  const beforeClay = owner(view).supply;
  view = await renovateThroughUi(ctx, view, "clay");
  assert.equal(owner(view).supply.clay, beforeClay.clay - hutRooms,
    "the clay renovation charges 1 clay per room");
  assert.equal(owner(view).supply.reed, beforeClay.reed - 1);
  view = await driveTo(api, view, RENOVATE_READY);
  assert.equal(rooms(owner(view)), hutRooms, "no rooms were built before the stone renovation");
  const beforeStone = owner(view).supply;
  view = await renovateThroughUi(ctx, view, "stone");
  assert.equal(owner(view).supply.stone, beforeStone.stone - hutRooms,
    "the stone renovation charges 1 stone per room");
  assert.equal(owner(view).supply.reed, beforeStone.reed - 1);

  // One stone room through the build UI: the editor sends the plain Build
  // detail and the engine settles the discounted price (3 stone + 2 reed),
  // never the undiscounted 5 stone.
  view = await driveTo(api, view, BUILD_READY);
  const oneRoom = await buildRoomsThroughUi(ctx, 1);
  view = oneRoom.view;
  assert.equal(rooms(owner(view)), 3, "one room was added");
  assert.equal(owner(view).supply.stone, oneRoom.stoneBefore - 3,
    "the discounted 3 stone are settled");
  assert.equal(owner(view).supply.reed, oneRoom.reedBefore - 2, "reed stays at 2 per room");

  // Two stone rooms in one build action: the discount applies per room.
  view = await driveTo(api, view, BUILD_READY);
  const twoRooms = await buildRoomsThroughUi(ctx, 2);
  view = twoRooms.view;
  assert.equal(rooms(owner(view)), 5, "two more rooms were added");
  assert.equal(owner(view).supply.stone, twoRooms.stoneBefore - 6,
    "each of the two rooms is settled at the discounted 3 stone");
  assert.equal(owner(view).supply.reed, twoRooms.reedBefore - 4, "2 reed per room");

  // Insufficient stone is rejected by the engine (2 stone < the 3 due).
  assert.ok(owner(view).supply.stone < 3, "the remaining stock cannot pay one room");
  // The last human work action snapshot: the two builds went through the
  // farm-expansion UI. Snapshotted before further driving, which may idle
  // on other spaces and append newer work events.
  const saved = await api("/api/save", {});
  const game = JSON.parse(saved.save_text).game;
  const workActions = game.log.events
    .filter(event => event.kind === "work" && event.player === 0)
    .map(event => event.payload?.Work?.action);
  assert.equal(workActions.at(-1)?.space, "farm_expansion");

  // The rejection needs a live work turn: drive to one first (the drive may
  // idle, e.g. across the round boundary or a harvest), then post the
  // unaffordable one-room build.
  view = await driveTo(api, view, BUILD_READY);
  await ctx.reload();
  const sites = await buildableSites(ctx);
  assert.ok(sites.length >= 1, "a further room site exists");
  const rejected = await ctx.page.request.post(new URL("/api/play", BASE).href, {
    data: {space: "farm_expansion", detail: {Build: {rooms: [sites[0]], stables: []}}},
  });
  assert.equal(rejected.ok(), false, "an unaffordable room build is rejected");
  assert.ok((await rejected.json()).error, "the server reports the rejection reason");
  const untouched = await state(ctx.page);
  assert.equal(rooms(owner(untouched)), 5, "no room was added by the rejected build");
  assert.equal(owner(untouched).supply.stone, owner(view).supply.stone,
    "the rejected build charged nothing");

  // The E150 display station: a decision-driven room build without a server
  // payment quote is priced by the browser fallback in the picker preview,
  // and the same fallback amount gates site affordability. On the real E150
  // owner it must show the discounted 3 stone per room and let 4 stone + 2
  // reed afford the room; with the discount removed the same fallback shows
  // the undiscounted 5 stone (exactly the fixed regression). Decision
  // fixtures mirror the committed d130-room-wood-payment e2e pattern: real
  // browser, real shipped editor, real engine-produced player state, only
  // the decision object is synthetic and nothing is posted.
  await ctx.reload();
  const probe = await ctx.page.evaluate(() => {
    // Pick a real adjacent empty cell from the owner's farm (the UI's own
    // canBuildAt adjacency rule); the post-build view may not carry
    // detail_hints when the round has already rotated away from seat 0.
    const farm = state.public.players[0].farm;
    let site = -1;
    for (let i = 0; i < farm.length && site < 0; i++) {
      if (farm[i].tile !== "Empty" || farm[i].stable) continue;
      const row = Math.floor(i / 5), col = i % 5, near = [];
      if (row > 0) near.push(i - 5);
      if (row < 2) near.push(i + 5);
      if (col > 0) near.push(i - 1);
      if (col < 4) near.push(i + 1);
      if (near.some(index => farm[index]?.tile === "Room")) site = i;
    }
    if (site < 0) throw new Error("no adjacent empty cell remains for the display probe");
    state.decision = {
      type: "build_rooms", player: 0, source_card: "E2E_E150_PROBE", decision_id: 9150,
      valid_sites: [site], default_sites: [site], reed_discount_per_room: 0,
      supply: {wood: 0, clay: 0, stone: 4, reed: 2, food: 0, grain: 0, vegetable: 0},
    };
    openBuildRooms();
    return {
      site,
      preview: document.querySelector(".pickerPreview")?.textContent ?? "",
      siteEnabled: !document.querySelector(`.pickerCells [data-site="${site}"]`)?.disabled,
    };
  });
  assert.match(probe.preview, /1部屋あたり 石3・葦2/,
    `the fallback must price the discounted 3 stone (got: ${JSON.stringify(probe.preview)})`);
  assert.doesNotMatch(probe.preview, /石5/, "the undiscounted 5-stone price must not appear");
  assert.equal(probe.siteEnabled, true,
    "4 stone + 2 reed afford the discounted room in the real UI gate");
  const control = await ctx.page.evaluate(site => {
    state.public.players[0].stone_room_cost_discount = 0;
    openBuildRooms();
    return {
      preview: document.querySelector(".pickerPreview")?.textContent ?? "",
      siteEnabled: !document.querySelector(`.pickerCells [data-site="${site}"]`)?.disabled,
    };
  }, probe.site);
  assert.match(control.preview, /石5・葦2/,
    `without E150 the same fallback shows the undiscounted price (got: ${JSON.stringify(control.preview)})`);
  assert.equal(control.siteEnabled, false,
    "4 stone no longer affords a room once the discount is removed");
  await ctx.page.evaluate(() => {
    state.public.players[0].stone_room_cost_discount = 2;
    delete state.decision;
    document.querySelector("#editor")?.close();
  });

  // The save -> load -> re-save round trip.
  await saveReload(ctx, loaded => {
    assert.equal(rooms(owner(loaded)), 5);
    assert.equal(owner(loaded).house, "stone");
    assert.equal(owner(loaded).stone_room_cost_discount, 2);
  });
  assert.deepEqual(errors, []);
});
