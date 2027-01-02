"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  finishHarvest, idle, playOccupation, saveReload, start,
} = require("./support/verify-batch7.cjs");

// Actual dealt E087, real Lessons, gathering, two work-phase boundaries,
// no direct resource, board, played-card or round-state injection.
test("E087: native R7 and R9 renovation choices reduce the selected resource", {
  timeout: 240000,
}, async t => {
  const ctx = await start(t, {players: 3, cardIds: ["E087"]});
  const {api, page, errors} = ctx;
  const outcomes = [];
  let completed = false;

  for (let seed = ctx.seed; seed < ctx.seed + 24 && !completed; seed++) {
    let view = seed === ctx.seed ? ctx.view : await api("/api/new", {
      players: 3, seed, budget: 1, card_set: ctx.deal.card_set,
    });
    if (!view.hand.includes("E087")) continue;
    const resolved = new Set();

    for (let step = 0; step < 100 && view.public.round <= 9; step++) {
      const round = view.public.round;
      const owner = view.public.players[0];
      const played = owner.played_cards.includes("E087");
      if (view.decision) {
        assert.equal(view.decision.type, "work_phase_end_renovate");
        assert.equal(view.decision.source_card, "E087");
        assert.ok([7, 9].includes(round), "E087 only offers in R7 and R9");
        assert.ok(!resolved.has(round), "one offer per round");
        const choice = round === 7 ? "material" : "reed";
        const target = round === 7 ? "clay" : "stone";
        const beforeHouse = round === 7 ? "wood" : "clay";
        assert.equal(owner.house, beforeHouse);
        const canPay = round === 7 ? owner.supply.clay >= 1 && owner.supply.reed >= 1
          : owner.supply.stone >= 2;
        if (!canPay) {
          outcomes.push(`seed ${seed}: R${round} intended discount not affordable`);
          break;
        }
        assert.ok(view.decision.options.some(option =>
          option.choice === choice && option.target_house === target),
        "the independently affordable discount must be offered");
        const original = view;
        await saveReload(ctx, loaded => assert.deepEqual(loaded.decision, original.decision));
        await ctx.reload();
        const label = round === 7 ? /^レンガの家・レンガ・石を軽減：/ : /^石の家・葦を軽減：/;
        const result = await ctx.uiPost("/api/decision", () =>
          page.getByRole("button", {name: label}).click());
        assert.equal(result.ok, true, result.text);
        view = result.view;
        const after = view.public.players[0];
        assert.equal(after.house, target);
        assert.equal(after.supply.clay, owner.supply.clay - (round === 7 ? 1 : 0));
        assert.equal(after.supply.stone, owner.supply.stone - (round === 9 ? 2 : 0));
        assert.equal(after.supply.reed, owner.supply.reed - (round === 7 ? 1 : 0));
        assert.deepEqual(view.public.workers_placed, original.public.workers_placed,
          "the card renovates without placing an extra worker");
        assert.equal(view.harvest?.phase, "feeding", "the normal harvest is still manual");
        resolved.add(round);
        view = await finishHarvest(api, view);
        assert.equal(view.public.round, round + 1);
        await saveReload(ctx, loaded => assert.deepEqual(loaded.public, view.public));
        if (round === 9) {
          assert.deepEqual([...resolved], [7, 9]);
          completed = true;
          break;
        }
        continue;
      }
      if (view.harvest) {
        // If a genuine affordable offer was due, no UI offer is a product
        // failure, not an unsuitable random fixture.
        if ([7, 9].includes(round) && played && !resolved.has(round)) {
          const affordable = round === 7
            ? owner.house === "wood" && owner.supply.clay >= 1 && owner.supply.reed >= 1
            : owner.house === "clay" && owner.supply.stone >= 2;
          assert.ok(!affordable, `affordable R${round} E087 offer must precede harvest`);
          outcomes.push(`seed ${seed}: R${round} setup lacked intended resources`);
          break;
        }
        view = await finishHarvest(api, view);
        continue;
      }
      if (round >= 8 && !resolved.has(7)) {
        outcomes.push(`seed ${seed}: R7 setup did not reach the required choice`);
        break;
      }
      const occupation = ["lessons", "extra_lessons"].find(space => view.legal.includes(space));
      if (!played && occupation) {
        const cost = view.detail_hints?.[occupation]?.occupation_cost ?? 0;
        if (owner.supply.food >= cost) {
          view = await playOccupation(ctx, "E087", occupation);
          continue;
        }
      }
      const needs = [
        [round <= 7 && owner.supply.clay < 2, "clay_pit"],
        [round <= 7 && owner.supply.reed < 2, "reed_bank"],
        [owner.supply.stone < 3, "western_quarry"],
        [owner.supply.stone < 3, "eastern_quarry"],
        [owner.supply.food < 5, "day_laborer"],
        [owner.supply.food < 5, "fishing"],
      ];
      const wanted = needs.find(([needed, space]) => needed && view.legal.includes(space));
      const action = wanted ? [wanted[1], "None"] : idle(view);
      assert.ok(action, "ordinary legal placement");
      view = await api("/api/play", {space: action[0], detail: action[1]});
    }
  }
  assert.ok(completed, `no genuine two-renovation game reached R9: ${outcomes.join("; ")}`);
  assert.deepEqual(errors, []);
});

test("E087: native R7 decline preserves house, supply, workers, and save/reload", {
  timeout: 180000,
}, async t => {
  const ctx = await start(t, {players: 3, cardIds: ["E087"]});
  const {api, page, errors} = ctx;
  const outcomes = [];
  let completed = false;

  for (let seed = ctx.seed; seed < ctx.seed + 24 && !completed; seed++) {
    let view = seed === ctx.seed ? ctx.view : await api("/api/new", {
      players: 3, seed, budget: 1, card_set: ctx.deal.card_set,
    });
    if (!view.hand.includes("E087")) continue;

    for (let step = 0; step < 100 && view.public.round <= 7; step++) {
      const round = view.public.round;
      const owner = view.public.players[0];
      const played = owner.played_cards.includes("E087");
      if (view.decision) {
        assert.equal(view.decision.type, "work_phase_end_renovate");
        assert.equal(view.decision.source_card, "E087");
        assert.equal(round, 7, "E087 offers in R7");
        const original = view;
        await saveReload(ctx, loaded => assert.deepEqual(loaded.decision, original.decision));
        await ctx.reload();
        const result = await ctx.uiPost("/api/decision", () =>
          page.getByRole("button", {name: "辞退する", exact: true}).click());
        assert.equal(result.ok, true, result.text);
        view = result.view;
        const after = view.public.players[0];
        assert.equal(after.house, "wood");
        assert.deepEqual(after.supply, original.public.players[0].supply);
        assert.deepEqual(view.public.workers_placed, original.public.workers_placed,
          "declining E087 places no worker");
        assert.equal(view.harvest?.phase, "feeding", "the normal harvest is still manual");
        view = await finishHarvest(api, view);
        assert.equal(view.public.round, 8);
        await saveReload(ctx, loaded => assert.deepEqual(loaded.public, view.public));
        completed = true;
        break;
      }
      if (view.harvest) {
        if (round === 7 && played) {
          const affordable = owner.house === "wood"
            && ((owner.supply.clay >= 1 && owner.supply.reed >= 1) || owner.supply.clay >= 2);
          assert.ok(!affordable, "affordable R7 E087 offer must precede harvest");
          outcomes.push(`seed ${seed}: R7 setup lacked clay/reed`);
          break;
        }
        view = await finishHarvest(api, view);
        continue;
      }
      const occupation = ["lessons", "extra_lessons"].find(space => view.legal.includes(space));
      if (!played && occupation) {
        const cost = view.detail_hints?.[occupation]?.occupation_cost ?? 0;
        if (owner.supply.food >= cost) {
          view = await playOccupation(ctx, "E087", occupation);
          continue;
        }
      }
      const needs = [
        [owner.supply.clay < 2, "clay_pit"],
        [owner.supply.reed < 1, "reed_bank"],
        [owner.supply.food < 5, "day_laborer"],
        [owner.supply.food < 5, "fishing"],
      ];
      const wanted = needs.find(([needed, space]) => needed && view.legal.includes(space));
      const action = wanted ? [wanted[1], "None"] : idle(view);
      assert.ok(action, "ordinary legal placement");
      view = await api("/api/play", {space: action[0], detail: action[1]});
    }
  }
  assert.ok(completed, `no genuine R7 decline game completed: ${outcomes.join("; ")}`);
  assert.deepEqual(errors, []);
});
