"use strict";
const { test } = require("node:test");
const assert = require("node:assert/strict");
const {connectBrowser} = require("./support/browser.cjs");

const base = process.env.AGRICOLA_WEB_URL || "http://127.0.0.1:8787/";
const woodSpaces = ["forest", "grove", "copse"];
const plain = [
  "day_laborer", "fishing", "traveling_players", "grain_seeds",
  "reed_bank", "clay_pit", "hollow", ...woodSpaces,
];

test("D088 played in Lessons: choose grain or wood only in the ordinary fence editor", async () => {
  const browser = await connectBrowser({ channel: "chrome", headless: true });
  try {
    const page = await browser.newPage({ locale: "ja-JP" });
    await page.goto(base);
    await page.waitForFunction(() => !!state && !document.querySelector("#new").disabled);

    async function api(path, data) {
      const response = await page.request.post(new URL(path, base).href, { data });
      assert.equal(response.ok(), true, await response.text());
      return response.json();
    }
    async function uiPost(path, act) {
      const [response] = await Promise.all([
        page.waitForResponse(r => new URL(r.url()).pathname === path && r.request().method() === "POST"),
        act(),
      ]);
      assert.equal(response.ok(), true, await response.text());
      const result = await response.json();
      await page.waitForFunction(() => !busy);
      return result;
    }
    async function finishHarvest(view) {
      await page.reload();
      await page.waitForFunction(phase => state?.harvest?.phase === phase && !busy, view.harvest.phase);
      while (view.harvest) {
        await page.locator("#actions").getByRole("button", { name: "収穫の詳細を指定" }).click();
        view = await uiPost("/api/harvest", () => page.locator("#confirm").click());
      }
      return view;
    }

    const baseline = await api("/api/new", { players: 4, seed: 42, budget: 1, preset: "implemented" });
    const millwright = baseline.card_definitions.find(card => card.id === "D088");
    assert.ok(millwright, "real D088 must be in the 4-player catalog");
    function filler(kind, index) {
      return {
        id: `D088_${kind}_${index}`, kind, cost: [], points: 0,
        effects: [{ Prerequisite: { rule: { minimum_round: 14 } } }],
      };
    }
    const card_set = { definitions: [
      millwright,
      ...Array.from({ length: 27 }, (_, i) => filler("occupation", i)),
      ...Array.from({ length: 28 }, (_, i) => filler("minor_improvement", i)),
    ] };
    let view;
    for (let seed = 1; seed <= 32; seed++) {
      const dealt = await api("/api/new", { players: 4, seed, budget: 1, card_set });
      if (dealt.hand.includes("D088") && dealt.legal.includes("lessons")) {
        view = dealt;
        break;
      }
    }
    assert.ok(view, "find an ordinary deal where the human can play D088");
    view = await api("/api/play", {
      space: "lessons", detail: { PlayOccupation: { card_id: "D088" } },
    });
    assert.ok(view.public.players[0].played_cards.includes("D088"));
    const total = xs => xs.reduce((a, b) => a + b, 0);
    function canChooseFence(current) {
      const p = current.public, supply = p.players[0].supply;
      const finalHarvestWorker = [4, 7, 9, 11, 13, 14].includes(p.round) &&
        total(p.workers_placed) + 1 === total(p.work_quota);
      return !finalHarvestWorker && current.legal.includes("fencing") &&
        supply.wood >= 4 && supply.grain >= 1;
    }
    for (let step = 0; step < 24 && !canChooseFence(view); step++) {
      if (view.harvest) {
        view = await finishHarvest(view);
        continue;
      }
      assert.equal(view.decision, null, "filler deck should offer no other card decisions");
      const supply = view.public.players[0].supply;
      const candidates = supply.grain === 0 ? ["grain_seeds", ...woodSpaces, ...plain] :
        supply.wood < 4 ? [...woodSpaces, ...plain] : plain;
      const space = candidates.find(id => view.legal.includes(id));
      assert.ok(space, `legal setup placement at round ${view.public.round}`);
      view = await api("/api/play", { space, detail: "None" });
    }
    assert.ok(canChooseFence(view), "legally reach an affordable four-edge fence with grain");
    const fixture = Buffer.from((await api("/api/save", {})).save_text);
    await page.reload();
    await page.waitForFunction(() => !!state && !busy);

    for (const [option, wood, grain] of [["g:1", 3, 1], ["wood", 4, 0]]) {
      const before = await uiPost("/api/load", () => page.locator("#loadGame").setInputFiles({
        name: "d088-normal-lessons.json", mimeType: "application/json", buffer: fixture,
      }));
      const start = before.public.players[0];
      assert.ok(start.played_cards.includes("D088"));
      await page.locator('#actions button[data-space="fencing"]').click();
      await page.locator("#pastures").fill("2");
      const tender = page.locator("#fenceTender");
      assert.equal(await tender.inputValue(), "", "D088 requires the player to choose a payment");
      await tender.selectOption(option);
      const result = await uiPost("/api/play", () => page.locator("#confirm").click());
      const end = result.public.players[0];
      assert.equal(end.fences.length, 4);
      assert.equal(end.supply.wood, start.supply.wood - wood);
      assert.equal(end.supply.grain, start.supply.grain - grain);
      assert.equal(end.supply.clay, start.supply.clay);
      await page.locator("#editor").waitFor({ state: "hidden" });
    }
  } finally {
    await browser.close();
  }
});
