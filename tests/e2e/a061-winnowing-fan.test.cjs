"use strict";

const { test } = require("node:test");
const assert = require("node:assert/strict");
const {connectBrowser} = require("./support/browser.cjs");
const base = process.env.AGRICOLA_WEB_URL || "http://127.0.0.1:8787/";
const url = path => new URL(path, base).href;

test("real A061 owner with a baking improvement selects the distinct harvest exchange in Chrome", { timeout: 120000 }, async () => {
  const browser = await connectBrowser({ channel: "chrome", headless: true });
  try {
    const page = await browser.newPage({ locale: "ja-JP" });
    await page.goto(base);
    async function api(path, data) {
      const response = await page.request.post(url(path), { data });
      assert.ok(response.ok(), await response.text());
      return response.json();
    }
    const standard = await api("/api/new", { players: 2, seed: 61, budget: 1, preset: "implemented" });
    const original = standard.card_definitions.find(card => card.id === "A061");
    assert.ok(original, "real A061 definition must be in the normal registry");
    const filler = (kind, i) => ({
      id: "A061_BROWSER_" + kind + "_" + i, kind, cost: [], points: 0,
      effects: [{ Prerequisite: { rule: { minimum_round: 14 } } }],
    });
    const definitions = [
      original,
      ...Array.from({ length: 14 }, (_, i) => filler("occupation", i)),
      ...Array.from({ length: 13 }, (_, i) => filler("minor_improvement", i)),
    ];
    let feeding = null;
    // Every candidate is an actual dealt game; the oven is bought from the
    // actual market, not added to an injected save or fixture player.
    for (let seed = 1; seed <= 48 && !feeding; seed++) {
      let view = await api("/api/new", { players: 2, seed, budget: 1, card_set: { definitions } });
      if (!view.hand.includes("A061")) continue;
      for (let turn = 0; turn < 8 && !view.harvest && !view.decision; turn++) {
        const owner = view.public.players[0];
        const owns = owner.played_cards.includes("A061");
        const oven = owner.improvements.some(id => ["fireplace2", "fireplace3"].includes(id));
        const market = view.public.improvement_market;
        const price = market.includes("fireplace2") ? 2 : market.includes("fireplace3") ? 3 : 4;
        let space, detail = "None";
        if (!owns && owner.supply.reed >= 1 && view.legal.includes("meeting_place")) {
          space = "meeting_place";
          detail = { PlayMinor: { card_id: "A061" } };
        } else if (!owns && owner.supply.reed < 1 && view.legal.includes("reed_bank")) {
          space = "reed_bank";
        } else if (!oven && price < 4 && owner.supply.clay >= price && view.legal.includes("major_improvement")) {
          space = "major_improvement";
          detail = { Buy: { improvement: price === 2 ? "fireplace2" : "fireplace3", instant_bake: 0 } };
        } else if (!oven && owner.supply.clay < price && view.legal.includes("clay_pit")) {
          space = "clay_pit";
        } else if (owner.supply.grain < 1 && view.legal.includes("grain_seeds")) {
          space = "grain_seeds";
        }
        space ??= ["day_laborer", "fishing", "forest", "clay_pit", "reed_bank", "hollow", "copse", "grove"]
          .find(s => view.legal.includes(s));
        if (!space) break;
        view = await api("/api/play", { space, detail });
      }
      const owner = view.harvest?.preview?.players[0];
      if (view.public.round === 4 && view.harvest?.phase === "feeding"
          && view.feeding_hints?.a061_bake_available && owner.supply.grain >= 1 && owner.supply.food >= 4) {
        feeding = view;
      }
    }
    assert.ok(feeding, "actual R4 with played A061, bought oven and payable grain");
    const before = feeding.harvest.preview.players[0].supply;
    await page.reload();
    await page.waitForFunction(() => state?.harvest?.phase === "feeding" && state.public.round === 4);
    await page.locator("#actions").getByRole("button", { name: "収穫の詳細を指定", exact: true }).click();
    const exchange = page.locator("#a061Bake");
    assert.equal(await exchange.count(), 1);
    assert.equal(await exchange.isChecked(), false);
    await exchange.check();
    const [response] = await Promise.all([
      page.waitForResponse(res => res.request().method() === "POST" && new URL(res.url()).pathname === "/api/harvest"),
      page.locator("#confirm").click(),
    ]);
    assert.equal(response.request().postDataJSON().feeding.a061_bake, true);
    assert.ok(response.ok(), await response.text());
    const after = await response.json();
    assert.equal(after.harvest.phase, "breeding");
    const projected = after.harvest.preview.players[0].supply;
    assert.equal(projected.grain, before.grain - 1);
    assert.equal(projected.food, before.food + 2 - 4);
    const complete = await api("/api/harvest", { breeding: { births: [], before_birth: null } });
    assert.equal(complete.public.round, 5);
    assert.equal(complete.public.players[0].supply.grain, projected.grain);
    assert.equal(complete.public.players[0].supply.food, projected.food);
  } finally {
    await browser.close();
  }
});
