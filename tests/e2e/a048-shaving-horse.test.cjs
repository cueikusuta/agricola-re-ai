"use strict";
const { test } = require("node:test");
const assert = require("node:assert/strict");
const {connectBrowser} = require("./support/browser.cjs");

const base = process.env.AGRICOLA_WEB_URL || "http://127.0.0.1:8787/";
const chrome = process.env.AGRICOLA_CHROME_BIN;
const url = path => new URL(path, base).href;

test("A048: Shaving Horse presents optional wood-to-food exchange in the browser", { timeout: 120000 }, async t => {
  const browser = await connectBrowser({
    ...(chrome ? { executablePath: chrome } : { channel: "chrome" }),
    headless: true,
  });
  t.after(() => browser.close());

  async function findOfferState(page, definitions) {
    async function api(path, data) {
      const response = await page.request.post(url(path), { data });
      assert.ok(response.ok(), await response.text());
      return response.json();
    }
    for (let seed = 1; seed <= 64; seed++) {
      let view = await api("/api/new", { players: 2, seed, budget: 1, card_set: { definitions } });
      if (!view.hand.includes("A048")) continue;
      if (view.public.active_player !== 0) continue;
      if (!view.legal.includes("forest")) continue;
      // Round 1 Turn 1: take Forest (+3 wood).
      view = await api("/api/play", { space: "forest", detail: "None" });
      if (view.decision || view.harvest) continue;
      // Round 1 Turn 2: play A048 at Meeting Place (-1 wood -> 2 wood, start player for R2).
      if (!view.legal.includes("meeting_place")) continue;
      view = await api("/api/play", { space: "meeting_place", detail: { PlayMinor: { card_id: "A048" } } });
      if (view.decision || view.harvest) continue;
      if (view.public.round !== 2 || view.public.active_player !== 0) continue;
      if (!view.legal.includes("forest")) continue;
      // Round 2 Turn 1: take Forest (2 + 3 = 5 wood -> optional A048 exchange).
      view = await api("/api/play", { space: "forest", detail: "None" });
      if (view.decision?.type === "a048_wood_exchange") {
        return view;
      }
    }
    return null;
  }

  for (const exchange of [true, false]) {
    await t.test(exchange ? "accept" : "decline", async () => {
      const page = await browser.newPage({ locale: "ja-JP" });
      try {
        await page.goto(base);
        await page.waitForFunction(() => !busy);
        const standardRes = await page.request.post(url("/api/new"), {
          data: { players: 2, seed: 48, budget: 1, preset: "implemented" },
        });
        assert.ok(standardRes.ok(), await standardRes.text());
        const standard = await standardRes.json();
        const actual = standard.card_definitions.find(card => card.id === "A048");
        assert.ok(actual, "real A048 registry definition");
        const filler = (kind, i) => ({
          id: "A048_BROWSER_" + kind + "_" + i,
          kind,
          cost: [],
          points: 0,
          effects: [{ Prerequisite: { rule: { minimum_round: 14 } } }],
        });
        const definitions = [
          actual,
          ...Array.from({ length: 14 }, (_, i) => filler("occupation", i)),
          ...Array.from({ length: 13 }, (_, i) => filler("minor_improvement", i)),
        ];

        const offer = await findOfferState(page, definitions);
        assert.ok(offer, "actual dealt A048 produces native optional wood exchange");
        assert.equal(offer.decision.source_card, "A048");
        assert.equal(offer.decision.wood_deposited, 3);
        assert.equal(offer.decision.wood_after, 5);
        assert.equal(offer.decision.optional, true);
        assert.equal(offer.decision.cancellable, false);
        const beforeFood = offer.public.players[0].supply.food;

        await page.reload();
        await page.waitForFunction(() => state?.decision?.type === "a048_wood_exchange");
        assert.match(await page.locator("#notice").textContent(), /削り馬.*木材3.*5/);
        assert.equal(await page.locator("#a048Choice_true").count(), 1);
        assert.equal(await page.locator("#a048Choice_false").count(), 1);
        assert.equal(await page.locator("#a048Cancel").count(), 0);

        const [response] = await Promise.all([
          page.waitForResponse(res => res.request().method() === "POST" && new URL(res.url()).pathname === "/api/decision"),
          page.locator("#a048Choice_" + exchange).click(),
        ]);
        assert.deepEqual(response.request().postDataJSON(), {
          decision_id: offer.decision.decision_id,
          exchange,
        });
        assert.ok(response.ok(), await response.text());
        const after = await response.json();
        assert.equal(after.decision, null);
        assert.equal(after.public.players[0].supply.wood, exchange ? 4 : 5);
        assert.equal(after.public.players[0].supply.food, beforeFood + (exchange ? 3 : 0));
      } finally {
        await page.close();
      }
    });
  }
});
