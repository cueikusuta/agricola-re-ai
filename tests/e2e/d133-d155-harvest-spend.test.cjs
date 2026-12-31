"use strict";

const { test } = require("node:test");
const assert = require("node:assert/strict");
const {connectBrowser} = require("./support/browser.cjs");
const base = process.env.AGRICOLA_WEB_URL || "http://127.0.0.1:8787/";
const url = path => new URL(path, base).href;

test("real D133 and D155 owner can select both linked harvest spends in the browser", { timeout: 120000 }, async () => {
  const browser = await connectBrowser({ channel: "chrome", headless: true });
  try {
    const page = await browser.newPage({ locale: "ja-JP" });
    await page.goto(base);
    async function api(path, data) {
      const response = await page.request.post(url(path), { data });
      assert.ok(response.ok(), await response.text());
      return response.json();
    }
    const standard = await api("/api/new", { players: 4, seed: 133, budget: 1, preset: "implemented" });
    const targets = ["D133", "D155"];
    const originals = targets.map(id => standard.card_definitions.find(card => card.id === id));
    assert.ok(originals.every(Boolean), "real normal-registry definitions for both occupations");
    const filler = (kind, i) => ({
      id: "HARVEST_SPEND_BROWSER_" + kind + "_" + i, kind, cost: [], points: 0,
      effects: [{ Prerequisite: { rule: { minimum_round: 14 } } }],
    });
    const definitions = [
      ...originals,
      ...Array.from({ length: 26 }, (_, i) => filler("occupation", i)),
      ...Array.from({ length: 28 }, (_, i) => filler("minor_improvement", i)),
    ];
    // Search actual dealt hands only; no direct supply or saved-game changes.
    let feeding = null;
    for (let seed = 1; seed <= 96 && !feeding; seed++) {
      let view = await api("/api/new", { players: 4, seed, budget: 1, card_set: { definitions } });
      if (!targets.every(id => view.hand.includes(id))) continue;
      for (let turn = 0; turn < 8 && !view.harvest && !view.decision; turn++) {
        const owner = view.public.players[0];
        const missing = targets.find(id => !owner.played_cards.includes(id));
        const lessons = ["lessons", "extra_lessons"].find(space => view.legal.includes(space));
        let space, detail = "None";
        if (missing && lessons && owner.supply.food >= 2) {
          space = lessons;
          detail = { PlayOccupation: { card_id: missing } };
        } else if (owner.supply.food < 5) {
          space = ["day_laborer", "fishing", "traveling_players"].find(s => view.legal.includes(s));
        } else if (owner.supply.wood < 2) {
          space = ["forest", "copse", "grove"].find(s => view.legal.includes(s));
        } else if (owner.supply.grain < 1 && view.legal.includes("grain_seeds")) {
          space = "grain_seeds";
        }
        space ??= ["day_laborer", "fishing", "forest", "grain_seeds", "clay_pit", "reed_bank", "hollow", "copse", "grove"]
          .find(s => view.legal.includes(s));
        if (!space) break;
        view = await api("/api/play", { space, detail });
      }
      const owner = view.harvest?.preview?.players[0];
      if (view.public.round === 4 && view.harvest?.phase === "feeding"
          && targets.every(id => owner.played_cards.includes(id))
          && owner.supply.wood >= 2 && owner.supply.grain >= 1 && owner.supply.food >= 4) {
        feeding = view;
      }
    }
    assert.ok(feeding, "reach a genuine four-player R4 with both played and affordable");
    const before = feeding.feeding_hints.spend_supply;
    await page.reload();
    await page.waitForFunction(() => state?.harvest?.phase === "feeding" && state.public.round === 4);
    await page.locator("#actions").getByRole("button", { name: "収穫の詳細を指定", exact: true }).click();
    const d133 = page.locator("#harvestSpend_D133"), d155 = page.locator("#harvestSpend_D155");
    assert.ok(!(await d133.isChecked()) && !(await d155.isChecked()));
    await d133.check();
    await d155.check();
    const [response] = await Promise.all([
      page.waitForResponse(res => res.request().method() === "POST" && new URL(res.url()).pathname === "/api/harvest"),
      page.locator("#confirm").click(),
    ]);
    assert.deepEqual(response.request().postDataJSON().feeding.spend_choices, { D133: 0, D155: 0 });
    assert.ok(response.ok(), await response.text());
    const after = await response.json();
    assert.equal(after.harvest.phase, "breeding");
    const projected = after.harvest.preview.players[0];
    assert.equal(projected.supply.wood, before.wood - 2);
    assert.equal(projected.supply.grain, before.grain);
    assert.equal(projected.supply.food, before.food + 3 - 4);
    const complete = await api("/api/harvest", { breeding: { births: [], before_birth: null } });
    assert.equal(complete.public.round, 5);
    assert.deepEqual(complete.public.players[0].supply, projected.supply);
    assert.equal(complete.public.players[0].bonus_points, projected.bonus_points);
  } finally {
    await browser.close();
  }
});
