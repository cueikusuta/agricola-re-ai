"use strict";

const { test } = require("node:test");
const assert = require("node:assert/strict");
const { chromium } = require("playwright-core");

const base = process.env.AGRICOLA_WEB_URL || "http://127.0.0.1:8787/";
const url = path => new URL(path, base).href;
const stageOne = new Set(["major_improvement", "fencing", "grain_utilization", "sheep_market"]);
const basic = ["day_laborer", "fishing", "traveling_players", "forest", "grove", "copse",
  "hollow", "clay_pit", "reed_bank", "grain_seeds", "resource_market"];
const acts = ["A151", "A152"];
const work = (space, detail = "None") => ({ space, detail });

function openingFacts(board) {
  const seat = board.players[0];
  const usedBySeat = board.players.map((_, seatIndex) => board.used_by_player?.[seatIndex] ?? []);
  return {
    stageOneOccupants: Object.fromEntries(board.revealed.slice(0, 4).filter(id => stageOne.has(id))
      .map(id => [id, board.space_occupants?.[id] ?? 0])),
    stageOneSeats: usedBySeat.map(spaces => spaces.filter(id => stageOne.has(id))),
    lessonSeats: usedBySeat.map(spaces => spaces.filter(id => id === "lessons" || id === "extra_lessons")),
    played: seat.played_cards.filter(id => acts.includes(id)),
    grain: seat.supply.grain, wood: seat.supply.wood, clay: seat.supply.clay,
    emptyFields: seat.farm.flatMap((slot, cell) => slot.tile?.Field?.crop === null ? [cell] : []),
    fireplace2: board.improvement_market.includes("fireplace2"),
  };
}

function available(view, space) {
  return view.legal.includes(space);
}

function openingWork(view) {
  const player = view.public.players[0];
  const emptyFields = player.farm.flatMap((slot, cell) => slot.tile?.Field?.crop === null ? [cell] : []);
  const sowFields = view.detail_hints?.grain_utilization?.sow_fields ?? [];
  const crops = emptyFields.filter(cell => sowFields.includes(cell))
    .map(cell => ({ cell, crop: "grain", extra: false }));
  const plowCell = view.detail_hints?.farmland?.plow_cells?.[0];
  const sheep = view.public.animal_accumulations.sheep_market || 0;
  const needs = player.supply;
  if (view.public.round < 4) {
    if (needs.clay < 2) {
      const clay = ["hollow", "clay_pit"].find(space => available(view, space));
      if (clay) return work(clay);
    }
    if (!emptyFields.length && needs.grain && available(view, "farmland") && plowCell != null)
      return work("farmland", { Plow: { cell: plowCell } });
    if (needs.grain === 0 && available(view, "grain_seeds")) return work("grain_seeds");
    if (needs.wood < 4) {
      const wood = ["forest", "grove", "copse"].find(space => available(view, space));
      if (wood) return work(wood);
    }
  } else {
    // Leave Major Improvement unoccupied. Give the other first-stage
    // spaces priority once this seat can actually perform their actions.
    if (available(view, "grain_utilization") && crops.length && needs.grain)
      return work("grain_utilization", { SowDetailed: { plantings: [crops[0]], baking: [] } });
    if (available(view, "fencing")) {
      const proposals = view.fence_hints?.proposals || [];
      if (proposals.length) {
        const { pastures, occupancy } = proposals[0];
        return work("fencing", occupancy?.length
          ? { FenceDetailed: { pastures, occupancy } } : { Fence: { pastures } });
      }
    }
    if (available(view, "sheep_market") && sheep > 0) {
      const pet = player.pet === null;
      return work("sheep_market", { Animals: { animal: "sheep", to_pastures: [], to_stables: [],
        pet, cook: 0, discard: sheep - Number(pet) } });
    }
    if (needs.clay < 2) {
      const clay = ["hollow", "clay_pit"].find(space => available(view, space));
      if (clay) return work(clay);
    }
  }
  const space = basic.find(id => available(view, id));
  return space ? work(space) : null;
}

test("A151: copied Major Improvement, A152 and manual R4 harvest survive replay", { timeout: 160000 }, async t => {
  const browser = await chromium.launch({ channel: "chrome", headless: true });
  try {
    const page = await browser.newPage({ locale: "ja-JP" });
    await page.goto(base);
    await page.waitForFunction(() => !!state && !document.querySelector("#new").disabled);
    async function api(path, data) {
      const response = await page.request.post(url(path), { data });
      assert.equal(response.ok(), true, await response.text());
      return response.json();
    }
    const standard = await api("/api/new", { players: 4, seed: 42, budget: 1, preset: "implemented" });
    assert.ok(!standard.card_definitions.some(card => card.id === "A151"), "normal pool is unchanged");
    const nightSchool = standard.card_definitions.find(card => card.id === "A152");
    assert.ok(nightSchool, "use actual A152 definition");
    // The ordinary registry filters A151's dormant legacy effect out of the
    // deal. Use the canonical catalog definition in this isolated test deck.
    // The API deals hands; neither a hand nor a save/replay log is edited.
    const minstrel = {
      id: "A151", kind: "occupation", cost: [], points: 0,
      effects: [
        { Prerequisite: { rule: { minimum_players: 4 } } },
        { StartRoundCopyUnusedRoundSpace: { max_round: 4 } },
        { ReturningHomeCopyEffect: { max_round: 4 } },
      ],
    };
    const filler = (kind, i) => ({ id: `MINSTREL_TEST_${kind}_${i}`, kind, cost: [], points: 0,
      effects: [{ Prerequisite: { rule: { minimum_round: 14 } } }] });
    const jobs = Array.from({ length: 26 }, (_, i) => filler("occupation", i));
    const minors = Array.from({ length: 28 }, (_, i) => filler("minor_improvement", i));
    const reset = (seed, apprentice = null) => api("/api/new", {
      players: 4, seed, budget: 1, extra: true,
      card_set: { definitions: [minstrel, nightSchool,
        ...jobs.map(card => card.id === apprentice ? { ...card, effects: [] } : card), ...minors] },
    });

    // Fixed search order, finite budget. Every candidate is an ordinary
    // deal and every action goes through the live Session API. No gating
    // assertion is waived when a seed misses the required occupancy.
    let testedDeals = 0, fixture;
    const misses = [];
    const seeds = [37, 77, ...Array.from({ length: 320 }, (_, i) => i + 1)
      .filter(seed => seed !== 37 && seed !== 77)];
    const declineKey = {
      minstrel_improvement: "improvement_plan", minstrel_fence: "fence_plan",
      minstrel_grain: "grain_plan", minstrel_sheep: "sheep_plan",
    };
    for (const seed of seeds) {
      if (testedDeals >= 18 || fixture) break;
      let view = await reset(seed);
      if (!acts.every(id => view.hand.includes(id))) continue;
      const apprentice = jobs.find(card => view.hand.includes(card.id))?.id;
      assert.ok(apprentice);
      testedDeals++;
      view = await reset(seed, apprentice);
      assert.ok([...acts, apprentice].every(id => view.hand.includes(id)));
      const missesForSeed = [];
      const r4Actions = [];
      let afterA152 = false;
      for (let step = 0; step < 18 && view.public.round <= 4; step++) {
        if (view.decision?.type === "minstrel_improvement" && view.public.round === 4) {
          const vacant = view.public.revealed.slice(0, 4).filter(space =>
            stageOne.has(space) && !(view.public.space_occupants[space] > 0));
          assert.deepEqual(vacant, ["major_improvement"]);
          const occupied = view.public.used_by_player;
          assert.ok(occupied.every(spaces => !spaces.includes("lessons") && !spaces.includes("extra_lessons")));
          if (view.public.players[0].supply.clay >= 2 && view.public.improvement_market.includes("fireplace2"))
            fixture = { view, seed, apprentice };
          else missesForSeed.push(`R4 no payable Fireplace2 (clay=${view.public.players[0].supply.clay}, market=${view.public.improvement_market.join(",")})`);
          break;
        }
        if (view.decision?.type === "night_school") {
          afterA152 = view.public.round === 4;
          view = await api("/api/decision", { decision_id: view.decision.decision_id, occupation: null });
          continue;
        }
        const earlyMinstrel = view.public.round < 4 && declineKey[view.decision?.type];
        if (earlyMinstrel) {
          view = await api("/api/decision", { decision_id: view.decision.decision_id, [earlyMinstrel]: null });
          continue;
        }
        if (view.decision || view.harvest) {
          const revealed = view.harvest?.preview ?? view.public;
          missesForSeed.push(JSON.stringify({
            round: view.public.round, stop: view.decision?.type || view.harvest.phase,
            afterA152, lastHumanActions: r4Actions, committed: openingFacts(view.public),
            withHarvestWork: openingFacts(revealed),
          }));
          break;
        }
        const toPlay = acts.find(id => view.hand.includes(id));
        const lessons = toPlay && ["lessons", "extra_lessons"].find(space => available(view, space));
        const action = lessons ? work(lessons, { PlayOccupation: { card_id: toPlay } }) : openingWork(view);
        if (!action) { missesForSeed.push("no target-opening action"); break; }
        if (view.public.round === 4)
          r4Actions.push({ action, legal: view.legal, facts: openingFacts(view.public) });
        view = await api("/api/play", action);
      }
      if (!fixture) misses.push(`seed ${seed}: ${missesForSeed.join(", ") || "round not reached"}`);
    }
    assert.ok(fixture, `no legal R4 Major Improvement fixture in ${testedDeals} deals: ${misses.join("; ")}`);
    const { view, seed, apprentice } = fixture;
    t.diagnostic(`ordinary four-seat deal seed ${seed}; only Major Improvement vacant`);
    assert.ok(acts.every(id => view.public.players[0].played_cards.includes(id)));
    assert.equal(view.harvest, null);

    const post = (res, path) => res.request().method() === "POST" && new URL(res.url()).pathname === path;
    async function clickAndRead(path, click) {
      const [response] = await Promise.all([page.waitForResponse(res => post(res, path)), click()]);
      assert.equal(response.ok(), true, await response.text());
      return response.json();
    }
    const save = async () => Buffer.from((await clickAndRead("/api/save", () => page.locator("#saveGame").click())).save_text);
    const load = buffer => clickAndRead("/api/load", () =>
      page.locator("#loadGame").setInputFiles({ name: "a151-test.json", mimeType: "application/json", buffer }));

    await page.reload();
    await page.waitForFunction(() => state?.decision?.type === "minstrel_improvement");
    const waiting = await save();
    async function assertRejectedWithoutChange(before, payload) {
      const response = await page.request.post(url("/api/decision"), { data: payload });
      assert.equal(response.status(), 400, await response.text());
      const stateResponse = await page.request.get(url("/api/state"));
      assert.equal(stateResponse.ok(), true, await stateResponse.text());
      const after = await stateResponse.json();
      assert.deepEqual(after.decision, before.decision);
      assert.deepEqual(after.hand, before.hand);
      assert.deepEqual(after.public, before.public);
      assert.deepEqual(after.harvest, before.harvest);
    }
    for (const accept of [true, false]) {
      const before = await load(waiting);
      assert.equal(before.decision.type, "minstrel_improvement");
      assert.deepEqual(before.public.returning_home, view.public.returning_home);
      // This ID does not match the current offer; it was not issued earlier.
      await assertRejectedWithoutChange(before, {
        decision_id: before.decision.decision_id + 1, improvement_plan: null,
      });
      let after;
      if (accept) {
        await page.locator("#actions").getByRole("button", { name: "改善を選ぶ", exact: true }).click();
        await page.locator("#buyKind").selectOption("major");
        await page.locator("#buy").selectOption("fireplace2");
        await page.locator("#mode").selectOption("Pay");
        after = await clickAndRead("/api/decision", () => page.locator("#confirm").click());
      } else {
        after = await clickAndRead("/api/decision", () =>
          page.locator("#actions").getByRole("button", { name: "辞退する", exact: true }).click());
      }
      assert.equal(after.public.players[0].improvements.includes("fireplace2"), accept);
      assert.equal(after.public.players[0].supply.clay, before.public.players[0].supply.clay - (accept ? 2 : 0));
      assert.equal(after.public.improvement_market.includes("fireplace2"), !accept);
      assert.deepEqual(after.public.space_occupants, before.public.space_occupants);
      assert.deepEqual(after.public.returning_home.placements, before.public.returning_home.placements);
      assert.equal(after.decision.type, "night_school");
      assert.ok(after.decision.options.some(choice => choice.card_id === apprentice));
      // Now use a genuinely issued but already answered A151 ID against A152.
      assert.notEqual(before.decision.decision_id, after.decision.decision_id);
      await assertRejectedWithoutChange(after, {
        decision_id: before.decision.decision_id, occupation: null,
      });

      const waitingForA152 = await load(await save());
      assert.equal(waitingForA152.decision.type, "night_school");
      const feeding = await clickAndRead("/api/decision", () =>
        page.locator("#actions").getByRole("button", { name: apprentice, exact: true }).click());
      assert.ok(feeding.public.players[0].played_cards.includes(apprentice));
      assert.equal(feeding.harvest.phase, "feeding");
      assert.equal(feeding.decision, null);
      const confirm = async () => {
        await page.locator("#actions").getByRole("button", { name: "収穫の詳細を指定" }).click();
        return clickAndRead("/api/harvest", () => page.locator("#confirm").click());
      };
      assert.equal((await confirm()).harvest.phase, "breeding");
      const next = await confirm();
      assert.equal(next.public.round, 5);
      assert.equal(next.harvest, null);
      const reloaded = await load(await save());
      assert.deepEqual(reloaded.public, next.public);
      assert.deepEqual(reloaded.hand, next.hand);
    }
  } finally {
    await browser.close();
  }
});
