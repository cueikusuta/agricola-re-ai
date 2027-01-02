"use strict";

const { test } = require("node:test");
const assert = require("node:assert/strict");
const { chromium } = require("playwright-core");

const base = process.env.AGRICOLA_WEB_URL || "http://127.0.0.1:8787/";
const url = path => new URL(path, base).href;

test("C099: place food through the normal final-harvest UI, then reload", { timeout: 120000 }, async t => {
  const browser = await chromium.launch({ channel: "chrome", headless: true });
  const page = await browser.newPage({ locale: "ja-JP" });
  t.after(async () => {
    try {
      const reset = await page.request.post(url("/api/new"), {
        data: { players: 2, seed: 42, budget: 1 },
      });
      assert.ok(reset.ok(), await reset.text());
      const fresh = await reset.json();
      assert.equal(fresh.public.round, 1);
      assert.equal(fresh.harvest, null);
      assert.equal(fresh.decision, null);
    } finally {
      await browser.close();
    }
  });

  await page.goto(base);
  await page.waitForFunction(() => !!state && !document.querySelector("#new").disabled);

  async function post(path, data) {
    const response = await page.request.post(url(path), { data });
    assert.ok(response.ok(), await response.text());
    return response.json();
  }

  async function clickPost(path, click) {
    const [response] = await Promise.all([
      page.waitForResponse(res => res.request().method() === "POST" && new URL(res.url()).pathname === path),
      click(),
    ]);
    assert.ok(response.ok(), await response.text());
    const next = await response.json();
    await page.waitForFunction(() => !busy);
    return next;
  }
  const actions = page.locator("#actions");
  async function harvest() {
    await actions.getByRole("button", { name: "収穫の詳細を指定", exact: true }).click();
    return clickPost("/api/harvest", () => page.locator("#confirm").click());
  }
  async function syncHarvest(view) {
    await page.reload();
    await page.waitForFunction(({ round, phase }) =>
      state?.public?.round === round && state?.harvest?.phase === phase && !busy,
    { round: view.public.round, phase: view.harvest.phase });
  }

  const standard = await post("/api/new", { players: 3, seed: 42, budget: 1, preset: "implemented" });
  const c099 = standard.card_definitions.find(card => card.id === "C099");
  assert.ok(c099, "C099 must come from the ordinary registry");
  const fillers = (kind, count) => Array.from({ length: count }, (_, i) => ({
    id: `C099_CHROME_${kind}_${i}`, kind, cost: [], points: 0,
    effects: [{ Prerequisite: { rule: { minimum_round: 14 } } }],
  }));
  const definitions = [c099, ...fillers("occupation", 20), ...fillers("minor_improvement", 21)];

  let view;
  for (let seed = 1; seed <= 24; seed++) {
    view = await post("/api/new", { players: 3, seed, budget: 1, card_set: { definitions } });
    if (view.hand.includes("C099") &&
        view.legal.includes("lessons") &&
        view.detail_hints?.lessons?.occupations?.includes("C099")) break;
  }
  assert.equal(view.public.round, 1);
  assert.ok(view.hand.includes("C099") && view.legal.includes("lessons") &&
    view.detail_hints?.lessons?.occupations?.includes("C099"), "ordinary R1 hand and legal lessons");

  // Ordinary play only: play C099, plow two fields, otherwise gather food.
  // CPU seats advance automatically between the human turns.
  let playedC099 = false;
  let plows = 0;
  for (let step = 0; step < 140 && view.public.round <= 14; step++) {
    if (view.public.round === 14 && view.harvest?.phase === "feeding") break;
    if (view.harvest) {
      assert.equal(view.harvest.phase, "feeding", "manual feeding starts the harvest");
      const round = view.public.round;
      await syncHarvest(view);
      view = await harvest();
      assert.equal(view.harvest?.phase, "breeding", `R${round} feeding advances to breeding`);
      view = await harvest();
      assert.equal(view.public.round, round + 1, `R${round} breeding advances the round`);
      continue;
    }
    assert.equal(view.decision, null);
    if (!playedC099 && view.hand.includes("C099") && view.legal.includes("lessons") &&
        view.detail_hints?.lessons?.occupations?.includes("C099")) {
      view = await post("/api/play", {
        space: "lessons",
        detail: { PlayOccupation: { card_id: "C099" } },
      });
      assert.ok(view.public.players[0].played_cards.includes("C099"));
      playedC099 = true;
      continue;
    }
    const plowCells = view.detail_hints?.farmland?.plow_cells ?? [];
    if (plows < 2 && view.legal.includes("farmland") && plowCells.length > 0) {
      view = await post("/api/play", {
        space: "farmland",
        detail: { Plow: { cell: plowCells[0] } },
      });
      plows += 1;
      continue;
    }
    const expectedFood = space => space === "day_laborer" ? 2 :
      space === "resource_market" ? 1 : (view.public.accumulations[space] ?? 0);
    const food = ["fishing", "day_laborer", "traveling_players", "resource_market"]
      .filter(space => view.legal.includes(space))
      .sort((a, b) => expectedFood(b) - expectedFood(a));
    const space = food[0] ?? ["grain_seeds", "reed_bank", "clay_pit", "hollow", "grove", "forest"]
      .find(space => view.legal.includes(space));
    assert.ok(space, `ordinary resource action at R${view.public.round}`);
    const detail = space === "resource_market" ? { MarketChoice: "stone" } : "None";
    view = await post("/api/play", { space, detail });
  }
  assert.equal(view.public.round, 14);
  assert.equal(view.harvest?.phase, "feeding");
  assert.ok(playedC099 && plows >= 2, "C099 played and two fields plowed through ordinary actions");

  const save = async () => Buffer.from((await clickPost("/api/save", () => page.locator("#saveGame").click())).save_text);
  const load = buffer => clickPost("/api/load", () => page.locator("#loadGame").setInputFiles({
    name: "c099.json", mimeType: "application/json", buffer,
  }));

  await syncHarvest(view);
  assert.equal((await harvest()).harvest.phase, "breeding");
  const offer = await harvest();
  assert.equal(offer.decision?.type, "c099_garden_designer");
  const [firstField, secondField] = offer.decision.fields;
  assert.ok(Number.isInteger(firstField), "an empty field is offered at scoring");
  const foodAtOffer = offer.public.players[0].supply.food;
  const bonusAtOffer = offer.public.players[0].bonus_points;
  assert.ok(Number.isInteger(secondField), "two empty fields are offered at scoring");
  assert.ok(foodAtOffer >= 8, `ordinary play must accumulate 8 food, got ${foodAtOffer}`);
  // Genuine R14 Chromium coverage (P1(1)): 8 on one field (0 points,
  // planted), mixed 7+1 (4 points), and decline. The Rust scenario/web
  // tests pin 1/4/7, mixed, non-threshold, overspend, and replay exactly;
  // this test proves the number-input UI with the whole-food budget
  // reaches the engine for the 8 case.
  const cases = [
    { name: "eight", plan: [[firstField, 8]], bonus: 0 },
    { name: "mixed", plan: [[firstField, 7], [secondField, 1]], bonus: 4 },
    { name: "decline", plan: null, bonus: 0 },
  ];
  const waiting = await save();

  for (const { name, plan, bonus } of cases) {
    const before = await load(waiting);
    assert.deepEqual(before.decision, offer.decision);
    assert.equal(before.public.players[0].supply.food, foodAtOffer);
    assert.equal(before.public.players[0].bonus_points, bonusAtOffer);
    await page.waitForFunction(() => state?.decision?.type === "c099_garden_designer" && !busy);
    const place = page.locator("#c099PlaceFood");
    await place.waitFor({ state: "visible" });
    // Insufficient rejection via the API: placements exceeding the food
    // budget must fail and leave the save unchanged.
    const overspend = await page.request.post(url("/api/decision"), {
      data: { decision_id: offer.decision.decision_id, placements: { [String(firstField)]: foodAtOffer + 1 } },
    });
    assert.ok(!overspend.ok(), `overspend must be rejected (${name})`);
    const afterOverspend = await page.request.get(url("/api/state"));
    assert.ok(afterOverspend.ok(), await afterOverspend.text());
    assert.equal((await afterOverspend.json()).decision?.type, "c099_garden_designer");
    if (plan) {
      for (const [field, amount] of plan) {
        await page.locator(`#c099Field_${field}`).fill(String(amount));
      }
      await page.waitForFunction(() => !document.querySelector("#c099PlaceFood").disabled);
    }
    const spend = plan ? plan.reduce((sum, [, amount]) => sum + amount, 0) : 0;
    const after = await clickPost("/api/decision", () =>
      (plan ? place : actions.getByRole("button", { name: "辞退する", exact: true })).click());
    assert.equal(after.public.finished, true);
    assert.equal(after.decision, null);
    assert.equal(
      after.public.players[0].supply.food,
      before.public.players[0].supply.food - spend,
    );
    assert.equal(
      after.public.players[0].bonus_points,
      before.public.players[0].bonus_points + bonus,
    );
    const garden = after.public.players[0].garden_designer_food_on_fields ?? {};
    if (plan) {
      for (const [field, amount] of plan) {
        assert.equal(garden[String(field)], amount);
      }
    } else {
      assert.deepEqual(garden, {});
    }
    const restored = await load(await save());
    assert.deepEqual(restored.public, after.public);
  }
});
