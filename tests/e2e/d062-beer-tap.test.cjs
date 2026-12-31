"use strict";

const { test } = require("node:test");
const assert = require("node:assert/strict");
const {connectBrowser} = require("./support/browser.cjs");
const base = process.env.AGRICOLA_WEB_URL || "http://127.0.0.1:8787/";
const url = path => new URL(path, base).href;

test("real D062 owner sends a linked grain-for-food choice through the browser", { timeout: 120000 }, async () => {
  const browser = await connectBrowser({ channel: "chrome", headless: true });
  try {
    const page = await browser.newPage({ locale: "ja-JP" });
    await page.goto(base);
    async function api(path, data) {
      const response = await page.request.post(url(path), { data });
      assert.ok(response.ok(), await response.text());
      return response.json();
    }
    const standard = await api("/api/new", { players: 2, seed: 62, budget: 1, preset: "implemented" });
    const original = standard.card_definitions.find(card => card.id === "D062");
    assert.ok(original, "real D062 definition must be in the normal registry");
    // Keep unrelated card effects out of a real dealt game. No supplied farm,
    // goods, round, placement or save-state mutations are used.
    const filler = (kind, i) => ({
      id: "D062_BROWSER_" + kind + "_" + i, kind, cost: [], points: 0,
      effects: [{ Prerequisite: { rule: { minimum_round: 14 } } }],
    });
    const definitions = [
      original,
      ...Array.from({ length: 14 }, (_, i) => filler("occupation", i)),
      ...Array.from({ length: 13 }, (_, i) => filler("minor_improvement", i)),
    ];
    let feeding = null;
    for (let seed = 1; seed <= 24 && !feeding; seed++) {
      let view = await api("/api/new", { players: 2, seed, budget: 1, card_set: { definitions } });
      if (!view.hand.includes("D062")) continue;
      for (let turn = 0; turn < 8 && !view.harvest; turn++) {
        assert.equal(view.decision, null);
        const player = view.public.players[0];
        const owns = player.played_cards.includes("D062");
        let space, detail = "None";
        if (!owns && player.supply.wood >= 1 && view.legal.includes("meeting_place")) {
          space = "meeting_place";
          detail = { PlayMinor: { card_id: "D062" } };
        } else if (!owns && player.supply.wood < 1 && view.legal.includes("forest")) {
          space = "forest";
        } else if (player.supply.grain < 4 && view.legal.includes("grain_seeds")) {
          space = "grain_seeds";
        } else {
          space = ["day_laborer", "fishing", "forest", "clay_pit", "reed_bank", "hollow", "copse", "grove"]
            .find(candidate => view.legal.includes(candidate));
        }
        assert.ok(space, "ordinary legal resource placement available");
        view = await api("/api/play", { space, detail });
      }
      const owner = view.harvest?.preview?.players[0];
      if (view.public.round === 4 && view.harvest?.phase === "feeding"
          && owner.played_cards.includes("D062")
          && owner.supply.grain >= 2 && owner.supply.food >= 4) {
        feeding = view;
      }
    }
    assert.ok(feeding, "a real R4 feeding with played D062 and affordable grain must be reached");
    const before = feeding.harvest.preview.players[0].supply;
    await page.reload();
    await page.waitForFunction(() => state?.harvest?.phase === "feeding" && state.public.round === 4);
    await page.locator("#actions").getByRole("button", { name: "収穫の詳細を指定", exact: true }).click();
    const beer = page.locator("#d062Grain");
    assert.equal(await beer.count(), 1);
    assert.equal(await beer.inputValue(), "0");
    assert.deepEqual(await beer.locator("option").evaluateAll(options => options.map(o => o.value)),
      ["0", ...[2, 3, 4].filter(n => n <= before.grain).map(String)]);
    await beer.selectOption("2");
    const [response] = await Promise.all([
      page.waitForResponse(res => res.request().method() === "POST" && new URL(res.url()).pathname === "/api/harvest"),
      page.locator("#confirm").click(),
    ]);
    assert.equal(response.request().postDataJSON().feeding.d062_grain, 2);
    assert.ok(response.ok(), await response.text());
    const after = await response.json();
    assert.equal(after.harvest.phase, "breeding");
    const projected = after.harvest.preview.players[0].supply;
    assert.equal(projected.grain, before.grain - 2);
    assert.equal(projected.food, before.food + 3 - 4);
    const complete = await api("/api/harvest", { breeding: { births: [], before_birth: null } });
    assert.equal(complete.public.round, 5);
    assert.equal(complete.public.players[0].supply.grain, projected.grain);
    assert.equal(complete.public.players[0].supply.food, projected.food);
  } finally {
    await browser.close();
  }
});
