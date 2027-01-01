"use strict";
const { test } = require("node:test");
const assert = require("node:assert/strict");
const {connectBrowser} = require("./support/browser.cjs");
const base = process.env.AGRICOLA_WEB_URL || "http://127.0.0.1:8787/";
const url = path => new URL(path, base).href;

test("a genuine E167 occupation presents the mandatory owner gift in the browser", { timeout: 120000 }, async () => {
  const browser = await connectBrowser({ channel: "chrome", headless: true });
  try {
    const page = await browser.newPage({ locale: "ja-JP" });
    await page.goto(base);
    async function api(path, data) {
      const response = await page.request.post(url(path), { data });
      assert.ok(response.ok(), await response.text());
      return response.json();
    }
    const standard = await api("/api/new", { players: 2, seed: 167, budget: 1, preset: "implemented" });
    const actual = standard.card_definitions.find(card => card.id === "E167");
    assert.ok(actual, "real E167 registry definition");
    const filler = (kind, i) => ({
      id: "E167_BROWSER_" + kind + "_" + i, kind, cost: [], points: 0,
      effects: [{ Prerequisite: { rule: { minimum_round: 14 } } }],
    });
    const definitions = [
      actual, ...Array.from({ length: 13 }, (_, i) => filler("occupation", i)),
      ...Array.from({ length: 14 }, (_, i) => filler("minor_improvement", i)),
    ];
    let offer = null;
    for (let seed = 1; seed <= 32 && !offer; seed++) {
      let view = await api("/api/new", { players: 2, seed, budget: 1, card_set: { definitions } });
      if (!view.hand.includes("E167")) continue;
      for (let turn = 0; turn < 6 && !view.harvest && !view.decision; turn++) {
        const lessons = ["lessons", "extra_lessons"].find(space => view.legal.includes(space));
        if (lessons && view.public.players[0].supply.food >= 1) {
          view = await api("/api/play", { space: lessons, detail: { PlayOccupation: { card_id: "E167" } } });
        } else {
          const space = ["day_laborer", "fishing", "forest", "clay_pit", "reed_bank", "grain_seeds"]
            .find(s => view.legal.includes(s));
          if (!space) break;
          view = await api("/api/play", { space, detail: "None" });
        }
        if (view.decision?.type === "e167_dairy_crier" && view.public.round < 4) {
          offer = view;
        }
      }
    }
    assert.ok(offer, "actual dealt E167 produces native mandatory gift");
    assert.deepEqual(offer.decision.options, [{ good: "food", amount: 2 }, { animal: "sheep", amount: 2 }]);
    const before = offer.public.players[0].supply.food;
    await page.reload();
    await page.waitForFunction(() => state?.decision?.type === "e167_dairy_crier");
    assert.equal(await page.locator("#e167Choice_0").count(), 1);
    assert.equal(await page.locator("#e167Choice_1").count(), 1);
    assert.equal(await page.locator("#actions").getByRole("button", { name: "辞退", exact: true }).count(), 0);
    const [response] = await Promise.all([
      page.waitForResponse(res => res.request().method() === "POST" && new URL(res.url()).pathname === "/api/decision"),
      page.locator("#e167Choice_0").click(),
    ]);
    assert.deepEqual(response.request().postDataJSON(), { decision_id: offer.decision.decision_id, choice_index: 0 });
    assert.ok(response.ok(), await response.text());
    const after = await response.json();
    assert.equal(after.public.players[0].supply.food, before + 2);
    assert.notEqual(after.decision?.type, "e167_dairy_crier");
  } finally {
    await browser.close();
  }
});
