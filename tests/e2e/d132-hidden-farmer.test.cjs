"use strict";

const { test } = require("node:test");
const assert = require("node:assert/strict");
const {connectBrowser} = require("./support/browser.cjs");

const base = process.env.AGRICOLA_WEB_URL || "http://127.0.0.1:8787/";
const url = path => new URL(path, base).href;

test("D132: pay or decline through the normal final-harvest UI, then reload", { timeout: 120000 }, async t => {
  const browser = await connectBrowser();
  const page = await browser.newPage({ locale: "ja-JP" });
  t.after(async () => {
    try {
      // Tests share the server. Reset even if this scenario stops at an
      // unanswered harvest or card decision; later draft tests reject that state.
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
  const d132 = standard.card_definitions.find(card => card.id === "D132");
  assert.ok(d132, "D132 must come from the ordinary registry");
  const fillers = (kind, count) => Array.from({ length: count }, (_, i) => ({
    id: `D132_CHROME_${kind}_${i}`, kind, cost: [], points: 0,
    effects: [{ Prerequisite: { rule: { minimum_round: 14 } } }],
  }));
  const definitions = [d132, ...fillers("occupation", 20), ...fillers("minor_improvement", 21)];

  let view;
  let winningSeed = 0;
  let seedsTried = 0;
  const scanStart = Date.now();
  for (let seed = 1; seed <= 24; seed++) {
    view = await post("/api/new", { players: 3, seed, budget: 1, card_set: { definitions } });
    seedsTried++;
    if (view.hand.includes("D132") &&
        view.legal.includes("lessons") &&
        view.detail_hints?.lessons?.occupations?.includes("D132")) {
      winningSeed = seed;
      break;
    }
  }
  t.diagnostic(`D132 deal: seed=${winningSeed} seedsTried=${seedsTried} elapsedMs=${Date.now() - scanStart}`);
  assert.equal(view.public.round, 1);
  assert.ok(view.hand.includes("D132") && view.legal.includes("lessons") &&
    view.detail_hints?.lessons?.occupations?.includes("D132"), "ordinary R1 hand and legal lessons");
  view = await post("/api/play", { space: "lessons", detail: { PlayOccupation: { card_id: "D132" } } });
  assert.ok(view.public.players[0].played_cards.includes("D132"));

  for (let step = 0; step < 60 && view.public.round <= 14; step++) {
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

  const save = async () => Buffer.from((await clickPost("/api/save", () => page.locator("#saveGame").click())).save_text);
  const load = buffer => clickPost("/api/load", () => page.locator("#loadGame").setInputFiles({
    name: "d132.json", mimeType: "application/json", buffer,
  }));

  await syncHarvest(view);
  assert.equal((await harvest()).harvest.phase, "breeding");
  const offer = await harvest();
  assert.equal(offer.decision?.type, "d132_exemption");
  assert.ok(offer.decision.maximum >= 1 && offer.decision.sites.length >= 1,
    "legal exemption with enough food after the final feeding");
  const waiting = await save();

  for (const accept of [true, false]) {
    const before = await load(waiting);
    assert.deepEqual(before.decision, offer.decision);
    const pay = actions.getByRole("button", { name: "選んだマスに食料を払う", exact: true });
    await pay.waitFor({ state: "visible" });
    assert.equal(await pay.isDisabled(), true);
    if (accept) {
      await actions.getByRole("checkbox", { name: `マス${offer.decision.sites[0]}`, exact: true }).check();
    }
    const after = await clickPost("/api/decision", () =>
      (accept ? pay : actions.getByRole("button", { name: "辞退する", exact: true })).click());
    assert.equal(after.public.finished, true);
    assert.equal(after.decision, null);
    assert.equal(after.public.players[0].supply.food, before.public.players[0].supply.food - Number(accept));
    const restored = await load(await save());
    assert.deepEqual(restored.public, after.public);
  }
});
