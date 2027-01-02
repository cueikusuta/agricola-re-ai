"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {openBrowser, client} = require("./optional-choice-helpers.cjs");
const {
  start,
  finishHarvest,
  loadSaveText,
  saveReload,
} = require("./support/verify-batch7.cjs");

const CARD = "A128";
const OFFER = "a128_riparian_builder";
const SPACE = "reed_bank";
const COLS = 5;
const ROWS = 3;
const BUILDING_GOODS = ["wood", "clay", "reed", "stone"];
const GOOD_LABELS = {wood: "木", clay: "粘土", reed: "葦", stone: "石"};
const OFFER_GOOD_NAMES = {wood: "木材", clay: "粘土", reed: "葦", stone: "石材"};
const WOOD_SPACES = ["forest", "grove", "copse"];
const CLAY_SPACES = ["hollow", "clay_pit"];
const SAFE_ORDERS = [
  "day_laborer",
  "fishing",
  "grain_seeds",
  "clay_pit",
  "resource_market",
  "hollow",
  "copse",
  "grove",
  "forest",
  "traveling_players",
  "farmland",
];
const NON_WOOD_SAFE_ORDERS = SAFE_ORDERS.filter(id => !WOOD_SPACES.includes(id));

// The controlled deal supplies the real held A128 definition (src/cards/band_a.rs)
// rather than an injected decision or a prebuilt save fixture. Pool membership
// remains held and is verified separately below.
const definition = {
  id: CARD,
  kind: "occupation",
  cost: [],
  points: 0,
  effects: [{OtherPlayerInterruptCard: {kind: "a128_shore_architect"}}],
};

const owner = view => view.public.players[0];
const supplyOf = (player, good) => player.supply[good] ?? 0;
const roomsOf = player => player.farm.filter(cell => cell.tile === "Room").length;

function legalRoomCells(player) {
  const pastureCells = new Set((player.pastures || []).flatMap(pasture => pasture.cells || []));
  const cells = [];
  for (let idx = 0; idx < player.farm.length; idx++) {
    const cell = player.farm[idx];
    if (cell.tile !== "Empty" || cell.stable || pastureCells.has(idx)) continue;
    const row = Math.floor(idx / COLS);
    const col = idx % COLS;
    const adjacent =
      (row > 0 && player.farm[(row - 1) * COLS + col].tile === "Room")
      || (row + 1 < ROWS && player.farm[(row + 1) * COLS + col].tile === "Room")
      || (col > 0 && player.farm[row * COLS + (col - 1)].tile === "Room")
      || (col + 1 < COLS && player.farm[row * COLS + (col + 1)].tile === "Room");
    if (adjacent) cells.push(idx);
  }
  return cells;
}

function expectedRoomCost(house) {
  if (house === "clay") return [["clay", 4], ["reed", 2]];
  if (house === "stone") return [["stone", 3], ["reed", 2]];
  return [["wood", 5], ["reed", 2]];
}

function canAffordCost(player, cost) {
  return cost.every(([good, amount]) => supplyOf(player, good) >= amount);
}

function formatCostText(cost) {
  return cost.map(([good, amount]) => `${amount} ${OFFER_GOOD_NAMES[good] || good}`).join("・");
}

function pickOccupationSpace(view) {
  if (view.legal.includes("lessons")) return "lessons";
  if (view.legal.includes("extra_lessons") && supplyOf(owner(view), "food") >= 1) {
    return "extra_lessons";
  }
  return null;
}

function assertOfferMatchesOwnerState(view, offer) {
  const me = owner(view);
  const expectedCost = expectedRoomCost(me.house);
  assert.equal(offer.player, 0);
  assert.equal(offer.source_card, CARD);
  assert.equal(offer.space, SPACE);
  assert.notEqual(offer.actor, 0, "A128 triggers only when another player uses Reed Bank");
  assert.equal(offer.house, me.house);
  assert.deepEqual(offer.cost, expectedCost);
  assert.ok(me.played_cards.includes(CARD), "owner must hold A128 in play");
  assert.ok(canAffordCost(me, expectedCost), "A128 opens only when discounted cost is affordable");
  assert.deepEqual(offer.valid_cells, legalRoomCells(me));
  assert.ok(offer.valid_cells.length >= 1, "A128 opens only when a legal room cell exists");
}

async function reachOffer(ctx, {targetHouse, seedLimit}) {
  const cardSet = ctx.deal.card_set;
  const seeds = [
    ctx.seed,
    ...Array.from({length: seedLimit}, (_, index) => index + 1).filter(seed => seed !== ctx.seed),
  ];
  let sawSelfReedBankNonTrigger = false;
  let sawInsufficientRivalOrNonTrigger = false;
  let skippedFinalWorkerOffers = 0;
  let skippedOtherHouseOffers = 0;

  for (const seed of seeds) {
    let view = await ctx.api("/api/new", {players: 4, seed, budget: 1, card_set: cardSet});
    if (!view.hand.includes(CARD)) continue;

    for (let step = 0; step < 400; step++) {
      if (view.decision) {
        if (view.decision.type !== OFFER) break;
        assertOfferMatchesOwnerState(view, view.decision);
        if (owner(view).house !== targetHouse) {
          skippedOtherHouseOffers += 1;
          view = await ctx.api("/api/decision", {
            decision_id: view.decision.decision_id,
            cell: null,
          });
          continue;
        }
        if (view.save_blocker) {
          skippedFinalWorkerOffers += 1;
          view = await ctx.api("/api/decision", {
            decision_id: view.decision.decision_id,
            cell: null,
          });
          continue;
        }
        return {
          view,
          seedUsed: seed,
          sawSelfReedBankNonTrigger,
          sawInsufficientRivalOrNonTrigger,
          skippedFinalWorkerOffers,
          skippedOtherHouseOffers,
        };
      }
      if (view.harvest) {
        view = await finishHarvest(ctx.api, view);
        continue;
      }
      if (view.public.finished) break;

      const me = owner(view);
      let space = null;
      let detail = "None";

      if (!me.played_cards.includes(CARD)) {
        const occSpace = pickOccupationSpace(view);
        if (occSpace) {
          space = occSpace;
          detail = {PlayOccupation: {card_id: CARD}};
        }
      }

      if (!space && targetHouse === "clay" && me.house === "wood") {
        const neededClay = roomsOf(me) + 4;
        if (
          supplyOf(me, "clay") >= neededClay
          && supplyOf(me, "reed") >= 3
          && view.legal.includes("house_redevelopment")
        ) {
          space = "house_redevelopment";
          detail = {Renovate: {bonus_improvement: null, instant_bake: 0, pastures: []}};
        } else if (supplyOf(me, "clay") < neededClay) {
          space = CLAY_SPACES.find(id => view.legal.includes(id)) || null;
        } else if (supplyOf(me, "reed") < 3) {
          space = ["reed_bank", "resource_market"].find(id => view.legal.includes(id)) || null;
        }
      }

      if (!space && targetHouse === "clay" && me.house === "clay") {
        if (supplyOf(me, "clay") < 4) {
          space = CLAY_SPACES.find(id => view.legal.includes(id)) || null;
        } else if (supplyOf(me, "reed") < 2) {
          space = ["reed_bank", "resource_market"].find(id => view.legal.includes(id)) || null;
        }
      }

      if (!space && targetHouse === "wood") {
        if (supplyOf(me, "wood") < 5) {
          space = WOOD_SPACES.find(id => view.legal.includes(id)) || null;
        } else if (supplyOf(me, "reed") < 2) {
          space = ["reed_bank", "resource_market"].find(id => view.legal.includes(id)) || null;
        }
      }

      if (!space) {
        const orders = targetHouse === "clay" && me.house === "wood"
          ? [...NON_WOOD_SAFE_ORDERS, ...WOOD_SPACES]
          : SAFE_ORDERS;
        space = orders.find(id => view.legal.includes(id)) || null;
      }
      if (!space) break;

      const roundBefore = view.public.round;
      const hadCard = me.played_cards.includes(CARD);
      view = await ctx.api("/api/play", {space, detail});
      if (space === "house_redevelopment") {
        assert.equal(owner(view).house, "clay", "renovation must advance wood house to clay");
      }
      if (view.public.round === roundBefore && hadCard && space === SPACE) {
        assert.notEqual(view.decision?.type, OFFER, "owner's own Reed Bank use must not open A128");
        sawSelfReedBankNonTrigger = true;
      }
      if (
        view.public.round === roundBefore
        && hadCard
        && !canAffordCost(owner(view), expectedRoomCost(owner(view).house))
      ) {
        assert.notEqual(view.decision?.type, OFFER, "insufficient resources must not open A128");
        sawInsufficientRivalOrNonTrigger = true;
      }
    }
  }

  assert.fail(`a real rival Reed Bank use must open a saveable ${targetHouse}-house A128 offer: ${seeds.join(",")}`);
}

async function loadThroughFileInput(ctx, saveText) {
  const [response] = await Promise.all([
    ctx.page.waitForResponse(r =>
      new URL(r.url()).pathname === "/api/load" && r.request().method() === "POST"),
    ctx.page.locator("#loadGame").setInputFiles({
      name: "a128-offer.json",
      mimeType: "application/json",
      buffer: Buffer.from(saveText),
    }),
  ]);
  const body = await response.text();
  assert.equal(response.ok(), true, `/api/load: ${body.slice(0, 400)}`);
  await ctx.page.waitForFunction(() => typeof state !== "undefined" && !busy);
  return JSON.parse(body);
}

async function assertStatsMatch(page, player) {
  const stats = await page.locator("#stats .stat").allTextContents();
  for (const good of BUILDING_GOODS) {
    const expected = `${GOOD_LABELS[good]} ${supplyOf(player, good)}`;
    assert.ok(stats.includes(expected), `expected stat "${expected}" in ${JSON.stringify(stats)}`);
  }
  const expectedRooms = `部屋 ${roomsOf(player)}`;
  assert.ok(stats.includes(expectedRooms), `expected stat "${expectedRooms}" in ${JSON.stringify(stats)}`);
}

async function assertOfferControls(page, offer) {
  assert.equal(await page.locator("#saveGame").isDisabled(), false, "non-final A128 offer must be saveable");
  const notice = await page.locator("#notice").textContent();
  assert.match(notice || "", /岸辺の建築士/);
  assert.ok(
    (notice || "").includes(formatCostText(offer.cost)),
    `notice must display formatted cost "${formatCostText(offer.cost)}": ${notice}`,
  );
  const declineButton = page.locator("#a128Decline");
  assert.equal(await declineButton.count(), 1);
  assert.equal(await declineButton.isVisible(), true);
  assert.equal(await declineButton.isEnabled(), true);
  for (const cell of offer.valid_cells) {
    const button = page.locator(`#a128Choice_${cell}`);
    assert.equal(await button.count(), 1, `missing cell button #a128Choice_${cell}`);
    assert.equal(await button.isVisible(), true);
    assert.equal(await button.isEnabled(), true);
  }
}

async function assertCommittedReplay(ctx, {
  after,
  initialEventCount,
  offerRound,
  offerDecisionId,
  expectedCell,
}) {
  let settled = after;
  if (
    settled.public.round > offerRound
    && settled.decision?.type === OFFER
    && settled.save_blocker
  ) {
    settled = await ctx.api("/api/decision", {
      decision_id: settled.decision.decision_id,
      cell: null,
    });
  }
  if (settled.harvest) {
    settled = await finishHarvest(ctx.api, settled);
  }
  const committedText = (await ctx.api("/api/save", {})).save_text;
  const committed = JSON.parse(committedText);
  const resolutionEvents = committed.game.log.events
    .slice(initialEventCount)
    .map(event => event.payload?.PendingResolution)
    .filter(entry =>
      entry
      && entry.player === 0
      && entry.decision_id === offerDecisionId
      && entry.resolution?.kind === "custom");
  assert.ok(
    resolutionEvents.some(entry => entry.resolution.payload?.cell === expectedCell),
    `expected custom PendingResolution for decision ${offerDecisionId} with cell=${JSON.stringify(expectedCell)}`,
  );

  await saveReload(ctx, loaded => assert.deepEqual(loaded.public, settled.public));
  const replayedText = (await ctx.api("/api/save", {})).save_text;
  assert.equal(replayedText, committedText, "save -> reload -> event replay must be byte-identical");
  assert.equal(
    JSON.parse(replayedText).game.log.integrity_hash,
    committed.game.log.integrity_hash,
    "log integrity hash must match after replay",
  );
}

async function verifyA128Branches(t, ctx, result, expectedHouse) {
  const {view, seedUsed, sawSelfReedBankNonTrigger, sawInsufficientRivalOrNonTrigger} = result;
  const offer = view.decision;
  const expectedCost = expectedRoomCost(expectedHouse);
  const expectedSpend = Object.fromEntries(expectedCost);

  t.diagnostic(
    `actual rival Reed Bank A128 (${expectedHouse}) seed=${seedUsed}`
    + ` R${view.public.round} actor=${offer.actor} cost=${JSON.stringify(offer.cost)}`
    + ` valid_cells=${JSON.stringify(offer.valid_cells)}`
    + ` selfNonTrigger=${sawSelfReedBankNonTrigger}`
    + ` insufficientNonTrigger=${sawInsufficientRivalOrNonTrigger}`,
  );

  assertOfferMatchesOwnerState(view, offer);
  assert.equal(offer.house, expectedHouse);
  assert.ok(offer.valid_cells.length >= 2, `owner must have a real cell choice: ${offer.valid_cells}`);

  const ownerBefore = owner(view);
  const roomsBefore = roomsOf(ownerBefore);
  const actorReedBefore = supplyOf(view.public.players[offer.actor], "reed");
  const initialSaveText = (await ctx.api("/api/save", {})).save_text;
  const initialEventCount = JSON.parse(initialSaveText).game.log.events.length;
  const unoffered = Array.from({length: COLS * ROWS}, (_, idx) => idx)
    .find(cell => !offer.valid_cells.includes(cell));
  assert.notEqual(unoffered, undefined, "farm must contain an unoffered cell for negative checks");

  const chosenCell = offer.valid_cells[offer.valid_cells.length - 1];
  const branches = [
    {kind: "decline", cell: null, selector: "#a128Decline"},
    {kind: "accept", cell: chosenCell, selector: `#a128Choice_${chosenCell}`},
  ];

  for (const branch of branches) {
    const restored = branch.kind === "decline"
      ? await loadThroughFileInput(ctx, initialSaveText)
      : await loadSaveText(ctx, initialSaveText);
    assert.deepEqual(restored.public, view.public);
    assert.deepEqual(restored.decision, offer);
    await assertOfferControls(ctx.page, offer);

    if (branch.kind === "decline") {
      const invalidPayloads = [
        {decision_id: offer.decision_id + 1, cell: offer.valid_cells[0]},
        {decision_id: offer.decision_id, cell: offer.valid_cells[0], actor: 2},
        {decision_id: offer.decision_id, cell: "1"},
        {decision_id: offer.decision_id, cell: unoffered},
        {decision_id: offer.decision_id, cell: 999},
        {decision_id: offer.decision_id, cancel: true},
      ];
      for (const bad of invalidPayloads) {
        const res = await ctx.page.request.post(new URL("/api/decision", ctx.page.url()).href, {
          data: bad,
        });
        assert.equal(res.ok(), false, `invalid payload must be rejected: ${JSON.stringify(bad)}`);
        assert.equal((await ctx.api("/api/save", {})).save_text, initialSaveText);
      }
    }

    const expectedPayload = {decision_id: offer.decision_id, cell: branch.cell};
    const [response] = await Promise.all([
      ctx.page.waitForResponse(r =>
        new URL(r.url()).pathname === "/api/decision" && r.request().method() === "POST"),
      ctx.page.locator(branch.selector).click(),
    ]);
    const body = await response.text();
    assert.equal(response.ok(), true, body);
    assert.deepEqual(response.request().postDataJSON(), expectedPayload);
    await ctx.page.waitForFunction(() => !busy);
    const after = JSON.parse(body);

    const projectedPlayers = after.harvest?.preview?.players ?? after.public.players;
    const projectedOwner = projectedPlayers[0];
    const projectedActor = projectedPlayers[offer.actor];

    if (after.public.round === view.public.round) {
      assert.notEqual(after.decision?.type, OFFER, "offer must not repeat on the same Reed Bank use");
    } else if (after.decision?.type === OFFER) {
      assert.ok(after.public.round > view.public.round, "only a later round may reopen A128");
    }

    if (after.harvest || after.public.round === view.public.round) {
      assert.equal(
        supplyOf(projectedActor, "reed"),
        actorReedBefore,
        "A128 must not divert the acting seat's collected reed",
      );
    } else {
      assert.ok(
        supplyOf(projectedActor, "reed") >= actorReedBefore,
        "A128 must not take reed away from the acting seat",
      );
    }

    if (branch.kind === "decline") {
      assert.equal(roomsOf(projectedOwner), roomsBefore);
      assert.deepEqual(projectedOwner.farm, ownerBefore.farm);
      for (const good of BUILDING_GOODS) {
        assert.equal(
          supplyOf(projectedOwner, good),
          supplyOf(ownerBefore, good),
          `decline must pay no ${good}`,
        );
      }
    } else {
      assert.equal(roomsOf(projectedOwner), roomsBefore + 1);
      assert.equal(projectedOwner.farm[chosenCell].tile, "Room");
      for (let idx = 0; idx < ownerBefore.farm.length; idx++) {
        if (idx === chosenCell) continue;
        assert.deepEqual(
          projectedOwner.farm[idx],
          ownerBefore.farm[idx],
          `cell ${idx} must stay untouched`,
        );
      }
      for (const good of BUILDING_GOODS) {
        const delta = expectedSpend[good] ?? 0;
        assert.equal(
          supplyOf(projectedOwner, good),
          supplyOf(ownerBefore, good) - delta,
          `${expectedHouse} accept must pay exactly ${delta} ${good}`,
        );
      }
      const chosenTile = ctx.page.locator("#farm .cell").nth(chosenCell);
      assert.equal(await chosenTile.getAttribute("title"), `農場マス${chosenCell} 部屋`);
      assert.match((await chosenTile.getAttribute("class")) || "", /\broom\b/);
    }

    await assertStatsMatch(ctx.page, projectedOwner);
    await assertCommittedReplay(ctx, {
      after,
      initialEventCount,
      offerRound: view.public.round,
      offerDecisionId: offer.decision_id,
      expectedCell: branch.cell,
    });
  }
}

// Pool-held: A128 Riparian Builder is implemented in the engine (implementation_status
// "tested") but is intentionally excluded from every deal pool by the shared
// CardPool rules, not by a Web-specific defect.
// CardPool excludes OtherPlayerInterruptCard kinds outside the live-dispatch allowlist (src/registry.rs); the helper is documented in docs/audit/A128-scenario-coverage-2026-12-20.md.
// Without releasing that protection the card cannot be obtained or played in
// the browser, so no card-level Web pass is recorded (web_test_status stays
// not_run). This test pins the pool-held state across all printed player counts.
test("A128: Riparian Builder is held out of the Web implemented deal pool for 2/3/4 players", {
  timeout: 120000,
}, async t => {
  const {page} = await openBrowser(t);
  const ui = client(page);
  for (const players of [2, 3, 4]) {
    const view = await ui.api("/api/new", {players, seed: 1, budget: 1, preset: "implemented"});
    const ids = view.card_definitions.map(card => card.id);
    assert.ok(!ids.includes(CARD), `A128 stays held out of the ${players}-player implemented pool`);
  }
});

test("A128: wood house owner selects a cell, declines, pays full cost and replays in Chromium", {
  timeout: 300000,
}, async t => {
  const ctx = await start(t, {players: 4, cardIds: [CARD], definitions: {[CARD]: definition}});
  const result = await reachOffer(ctx, {targetHouse: "wood", seedLimit: 32});
  await verifyA128Branches(t, ctx, result, "wood");
  assert.deepEqual(ctx.errors, []);
});

test("A128: clay house owner receives 1-clay discount, selects a cell, declines and replays in Chromium", {
  timeout: 300000,
}, async t => {
  const ctx = await start(t, {players: 4, cardIds: [CARD], definitions: {[CARD]: definition}});
  const result = await reachOffer(ctx, {targetHouse: "clay", seedLimit: 48});
  await verifyA128Branches(t, ctx, result, "clay");
  assert.deepEqual(ctx.errors, []);
});
