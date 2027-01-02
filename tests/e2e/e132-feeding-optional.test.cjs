"use strict";

const { test } = require("node:test");
const assert = require("node:assert/strict");
const {connectBrowser} = require("./support/browser.cjs");
const base = process.env.AGRICOLA_WEB_URL || "http://127.0.0.1:8787/";
const url = path => new URL(path, base).href;

test("ordinary R4 feeding submits without a visible E132 switch", { timeout: 120000 }, async () => {
  const browser = await connectBrowser({ channel: "chrome", headless: true });
  try {
    const page = await browser.newPage({ locale: "ja-JP" });
    await page.goto(base);
    async function api(path, data) {
      const response = await page.request.post(url(path), { data });
      assert.ok(response.ok(), await response.text());
      return response.json();
    }
    const standard = await api("/api/new", { players: 4, seed: 42, budget: 1, preset: "implemented" });
    const original = standard.card_definitions.find(card => card.id === "E132");
    assert.ok(original, "the actual E132 definition must come from the normal registry");
    const filler = (kind, i) => ({
      id: `E132_TEST_${kind}_${i}`, kind, cost: [], points: 0,
      effects: [{ Prerequisite: { rule: { minimum_round: 14 } } }],
    });
    const definitions = [original,
      ...Array.from({ length: 27 }, (_, i) => filler("occupation", i)),
      ...Array.from({ length: 28 }, (_, i) => filler("minor_improvement", i))];
    for (const own of [false, true]) {
      let view;
      for (let seed = 1; seed <= 48; seed++) {
        view = await api("/api/new", { players: 4, seed, budget: 1, card_set: { definitions } });
        if (!own || (view.hand.includes("E132") && view.legal.includes("lessons"))) break;
      }
      if (own) {
        assert.ok(view.hand.includes("E132") && view.legal.includes("lessons"));
        view = await api("/api/play", { space: "lessons", detail: { PlayOccupation: { card_id: "E132" } } });
      }
      const safe = ["day_laborer", "fishing", "forest", "clay_pit", "reed_bank", "hollow", "copse", "grove"];
      for (let i = 0; i < 12 && !view.harvest; i++) {
        assert.equal(view.decision, null);
        const space = safe.find(space => view.legal.includes(space));
        assert.ok(space, "ordinary legal work without sowing or vegetable seeds");
        view = await api("/api/play", { space, detail: "None" });
      }
      assert.equal(view.public.round, 4);
      assert.equal(view.harvest?.phase, "feeding");
      assert.equal(view.public.players[0].played_cards.includes("E132"), own);
      assert.equal(view.harvest.preview.players[0].supply.vegetable, 0);
      await page.reload();
      await page.waitForFunction(() => state?.harvest?.phase === "feeding" && state.public.round === 4);
      await page.locator("#actions").getByRole("button", { name: "収穫の詳細を指定", exact: true }).click();
      assert.equal(await page.locator("#e132Exchange").count(), 0);
      const [response] = await Promise.all([
        page.waitForResponse(res => res.request().method() === "POST" && new URL(res.url()).pathname === "/api/harvest"),
        page.locator("#confirm").click(),
      ]);
      assert.equal(response.request().postDataJSON().feeding.e132_exchange, false);
      assert.ok(response.ok(), await response.text());
      assert.equal((await response.json()).harvest.phase, "breeding");
    }
  } finally {
    await browser.close();
  }
});
