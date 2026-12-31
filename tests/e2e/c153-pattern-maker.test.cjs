"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const h = require("./card-batch3-helpers.cjs");
const {
  finishHarvest,
  playOccupation,
  saveReload,
  start,
} = require("./support/verify-batch7.cjs");

// C153 原型製作者 (Pattern Maker, data/bga-card-specs/C153.json,
// review.status bga_checked, decision_owner: owner):
//   他のプレイヤーが改築するたび、自分の木材2を小麦1・食料1・ボーナス点1と
//   交換できる。（任意）
//
// This file documents the P1 acceptance gap on the canonical Web route.
// The printed "may" is optional and owned by the C153 owner, but the engine's
// V01 renovation reaction (`src/renovation_reaction_ops.rs`,
// `src/other_player_interrupt_t3_ops.rs::c153_exchange_on_other_renovation`)
// settles it synchronously inside the other player's renovation: affordability
// alone decides, with no pending, no Web view and no accept/decline answer.
// Contrast A037 大枠のこぎり, whose identical "pay wood on a renovation" shape
// is an owner decision (`PendingKind::RenovationExchange`, Web view
// `a037_renovation_exchange`, preview/commit parity).
//
// The tests seat C153 explicitly through custom card definitions because
// `registry::has_unwired_gameplay_effect` keeps the unwired
// `OtherPlayerInterruptCard` out of every dealt pool. The card itself is played
// through the real browser Lessons UI; every subsequent observation comes from
// the real HTTP endpoints of the Web server.

const NEUTRAL_OWN_FOOD = {
  day_laborer: 2,
  clay_pit: 0,
  hollow: 0,
  reed_bank: 0,
};

function houseSteps(before, after) {
  if (before === after) return 0;
  if (before === "wood" && after === "clay") return 1;
  if (before === "clay" && after === "stone") return 1;
  if (before === "wood" && after === "stone") return 2; // ambiguous 1..2
  throw new Error(`unexpected house transition ${before} -> ${after}`);
}

function roomsOf(playerState) {
  return playerState.farm.filter(cell => cell.tile === "Room").length;
}

function cpuRenovationCount(before, after) {
  let min = 0;
  let max = 0;
  const renovators = [];
  for (let seat = 1; seat < after.players.length; seat++) {
    if (before.players[seat].house === after.players[seat].house) continue;
    const maxSteps = houseSteps(before.players[seat].house, after.players[seat].house);
    min += 1;
    max += maxSteps;
    renovators.push(seat);
  }
  return {min, max, renovators};
}

class SeedAbort extends Error {}

async function settlePauses(send, view) {
  let current = view;
  let sawHarvest = false;
  for (let guard = 0; guard < 24; guard++) {
    if (current.decision) {
      throw new SeedAbort(`unexpected decision ${current.decision.type}`);
    }
    if (current.harvest) {
      sawHarvest = true;
      current = await finishHarvest(send, current);
      continue;
    }
    return {view: current, sawHarvest};
  }
  throw new SeedAbort("pause resolution did not settle");
}

test("C153: stays out of the Web implemented deal pool for 2/3/4 players", {
  timeout: 120000,
}, async t => {
  const {errors, send} = await h.openPage(t);
  for (const players of [2, 3, 4]) {
    const view = await send("/api/new", {players, seed: 1, budget: 1, preset: "implemented"});
    const cardIds = view.card_definitions.map(card => card.id);
    assert.ok(!cardIds.includes("C153"),
      "C153 stays held out of the " + players + "-player implemented pool");
  }
  assert.deepEqual(errors, []);
});

test("C153: another seat's real renovation auto-applies the printed optional exchange with no owner decision", {
  timeout: 300000,
}, async t => {
  let proved = false;
  let drives = 0;

  for (let seed = 1; seed <= 40 && !proved && drives < 8; seed++) {
    let ctx;
    try {
      ctx = await start(t, {
        players: 4,
        cardIds: ["C153"],
        definitions: {C153: h.CUSTOM_CARD_DEFINITIONS.C153},
      });
    } catch (error) {
      if (error instanceof SeedAbort) continue;
      throw error;
    }
    // `dealWithCards` searches for a seed that puts C153 in the human hand.
    if (!ctx.view.hand.includes("C153")) continue;
    drives++;

    let view = await playOccupation(ctx, "C153");
    try {
      assert.ok(view.public.players[0].played_cards.includes("C153"),
        "C153 reached the played area through the browser Lessons UI");
      assert.equal(view.decision ?? null, null, "playing C153 itself needs no decision");
      await saveReload(ctx, loaded => {
        assert.deepEqual(loaded.public, view.public, "save/reload after playing C153");
      });

      for (let step = 0; step < 160 && !proved; step++) {
        if (view.decision || view.harvest) {
          view = (await settlePauses(ctx.api, view)).view;
          continue;
        }
        if (view.public.finished) {
          throw new SeedAbort("game finished without an observed other-seat renovation");
        }
        const before = view.public;
        const owner = before.players[0];
        const legal = view.legal || [];

        // Keep the owner able to pay 2 wood twice over before any bundle where
        // a CPU renovation may occur, so affordability never becomes the
        // reason the printed optional exchange declines.
        let space;
        if (owner.supply.wood < 6) {
          space = ["forest", "copse", "grove"].find(id => legal.includes(id));
        } else {
          space = ["day_laborer", "clay_pit", "reed_bank", "hollow", "fishing"]
            .find(id => legal.includes(id));
        }
        if (!space) throw new SeedAbort(`no driver space at round ${before.round}`);

        const beforeOwner = before.players[0];
        const beforeWood = beforeOwner.supply.wood;
        const beforeGrain = beforeOwner.supply.grain;
        const beforeFood = beforeOwner.supply.food;
        const beforeBonus = beforeOwner.bonus_points ?? 0;

        const raw = await ctx.api("/api/play", {space, detail: "None"});
        if (raw.decision) {
          throw new SeedAbort(`unexpected decision ${raw.decision.type}`);
        }
        const settled = await settlePauses(ctx.api, raw);
        view = settled.view;
        const after = view.public;

        // Only a clean same-round neutral bundle gives exact accounting:
        // harvesting changes grain/food, and accumulating wood spaces change
        // the owner's wood independently of C153.
        if (settled.sawHarvest || after.round !== before.round ||
            !(space in NEUTRAL_OWN_FOOD)) {
          continue;
        }
        const renovations = cpuRenovationCount(before, after);
        if (renovations.min === 0 || renovations.min !== renovations.max) continue;
        const steps = renovations.min;
        const ownFood = NEUTRAL_OWN_FOOD[space];
        // If the owner could not afford 2 wood per renovation, the auto-decline
        // path (not the missing-decision path) is what happened.
        if (beforeWood < 2 * steps) continue;

        const ownerAfter = after.players[0];
        assert.equal(view.decision ?? null, null,
          "the printed optional exchange never surfaces an owner decision");
        assert.equal(ownerAfter.supply.wood, beforeWood - 2 * steps,
          `the owner paid 2 wood per other-seat renovation without choosing (${beforeWood} -> ${ownerAfter.supply.wood})`);
        assert.equal(ownerAfter.supply.grain, beforeGrain + steps,
          "the owner gained 1 grain per other-seat renovation without choosing");
        assert.equal(ownerAfter.supply.food, beforeFood + ownFood + steps,
          "the owner gained 1 food per other-seat renovation without choosing");
        assert.equal(ownerAfter.bonus_points ?? 0, beforeBonus + steps,
          "the owner gained 1 bonus point per other-seat renovation without choosing");

        // The renovating seat independently pays its own renovation resources.
        const actor = renovations.renovators[0];
        assert.equal(after.workers_placed[actor], before.workers_placed[actor] + 1,
          "the renovating seat placed its own worker");

        await saveReload(ctx, loaded => {
          assert.deepEqual(loaded.public, view.public,
            "the auto-applied exchange survives save -> reload with identical public state");
        });
        assert.deepEqual(ctx.errors, []);
        console.log(
          `C153 P1 evidence: seed=${seed} round=${after.round} seat=${actor} ` +
          `ownerWood ${beforeWood}->${ownerAfter.supply.wood} ` +
          `grain +${steps} food +${steps} bonus +${steps} decision=null`,
        );
        proved = true;
      }
    } catch (error) {
      if (!(error instanceof SeedAbort)) throw error;
    }
  }

  assert.ok(proved, "no Web game produced an observable other-seat renovation with a C153 owner");
});

test("C153: the owner's own renovation does not fire the exchange", {
  timeout: 300000,
}, async t => {
  let proved = false;
  let drives = 0;

  for (let seed = 1; seed <= 40 && !proved && drives < 8; seed++) {
    let ctx;
    try {
      ctx = await start(t, {
        players: 4,
        cardIds: ["C153"],
        definitions: {C153: h.CUSTOM_CARD_DEFINITIONS.C153},
      });
    } catch (error) {
      if (error instanceof SeedAbort) continue;
      throw error;
    }
    if (!ctx.view.hand.includes("C153")) continue;
    drives++;

    let view = await playOccupation(ctx, "C153");
    try {
      for (let step = 0; step < 160 && !proved; step++) {
        if (view.decision || view.harvest) {
          view = (await settlePauses(ctx.api, view)).view;
          continue;
        }
        if (view.public.finished) {
          throw new SeedAbort("game finished before the owner's own renovation");
        }
        const before = view.public;
        const owner = before.players[0];
        const legal = view.legal || [];
        if (owner.house === "wood" &&
            legal.includes("house_redevelopment") &&
            owner.supply.clay >= roomsOf(owner) &&
            owner.supply.reed >= 1) {
          const beforeWood = owner.supply.wood;
          const beforeGrain = owner.supply.grain;
          const beforeFood = owner.supply.food;
          const beforeBonus = owner.bonus_points ?? 0;
          const raw = await ctx.api("/api/play", {
            space: "house_redevelopment",
            detail: {Renovate: {bonus_improvement: null, instant_bake: 0, pastures: []}},
          });
          if (raw.decision) throw new SeedAbort(`unexpected decision ${raw.decision.type}`);
          const settled = await settlePauses(ctx.api, raw);
          view = settled.view;
          const after = view.public;
          if (settled.sawHarvest || after.round !== before.round ||
              cpuRenovationCount(before, after).min !== 0) {
            continue;
          }
          assert.equal(view.public.players[0].house, "clay",
            "the owner's own wood -> clay renovation completed");
          assert.equal(view.public.players[0].supply.wood, beforeWood,
            "the owner's own renovation must not fire the exchange");
          assert.equal(view.public.players[0].supply.grain, beforeGrain,
            "no grain from the owner's own renovation");
          assert.equal(view.public.players[0].supply.food, beforeFood,
            "no food from the owner's own renovation");
          assert.equal(view.public.players[0].bonus_points ?? 0, beforeBonus,
            "no bonus point from the owner's own renovation");
          await saveReload(ctx, loaded => {
            assert.deepEqual(loaded.public, view.public, "save/reload after own renovation");
          });
          assert.deepEqual(ctx.errors, []);
          proved = true;
          continue;
        }
        let space;
        if (owner.house === "wood" && owner.supply.clay < roomsOf(owner)) {
          space = ["clay_pit", "hollow"].find(id => legal.includes(id));
        } else if (owner.house === "wood" && owner.supply.reed < 1) {
          space = ["reed_bank", "day_laborer"].find(id => legal.includes(id));
        } else {
          space = ["day_laborer", "fishing", "clay_pit", "reed_bank", "forest"]
            .find(id => legal.includes(id));
        }
        if (!space) throw new SeedAbort(`no driver space at round ${before.round}`);
        const raw = await ctx.api("/api/play", {space, detail: "None"});
        if (raw.decision) throw new SeedAbort(`unexpected decision ${raw.decision.type}`);
        view = (await settlePauses(ctx.api, raw)).view;
      }
    } catch (error) {
      if (!(error instanceof SeedAbort)) throw error;
    }
  }

  assert.ok(proved, "no Web game produced the owner's own renovation as a negative case");
});
