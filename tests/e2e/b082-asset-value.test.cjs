"use strict";

const { test } = require("node:test");
const assert = require("node:assert/strict");
const {connectBrowser} = require("./support/browser.cjs");

const base = process.env.AGRICOLA_WEB_URL || "http://127.0.0.1:8787/";
const url = path => new URL(path, base).href;
const foodSpaces = ["fishing", "traveling_players", "day_laborer", "resource_market"];
const safeSpaces = ["grain_seeds", "reed_bank", "clay_pit", "hollow", "copse", "grove", "forest"];

test("B082: choose stone or decline after ordinary R4 feeding and breeding, with replay", { timeout: 120000 }, async () => {
  const browser = await connectBrowser({ channel: "chrome", headless: true });
  try {
    const page = await browser.newPage({ locale: "ja-JP" });
    await page.goto(base);
    await page.waitForFunction(() => !!state && !document.querySelector("#new").disabled);

    async function api(path, data) {
      const response = await page.request.post(url(path), { data });
      assert.ok(response.ok(), await response.text());
      return response.json();
    }
    const standard = await api("/api/new", { players: 4, seed: 42, budget: 1, preset: "implemented" });
    const b082 = standard.card_definitions.find(card => card.id === "B082");
    assert.ok(b082, "take the real definition from the ordinary registry");
    const filler = (kind, i) => ({
      id: `B082_TEST_${kind}_${i}`, kind, cost: [], points: 0,
      effects: [{ Prerequisite: { rule: { minimum_round: 14 } } }],
    });
    const definitions = [b082,
      ...Array.from({ length: 28 }, (_, i) => filler("occupation", i)),
      ...Array.from({ length: 27 }, (_, i) => filler("minor_improvement", i))];

    let fixture;
    const misses = [];
    for (let seed = 1; seed <= 48 && !fixture; seed++) {
      let view = await api("/api/new", { players: 4, seed, extra: true, budget: 1, card_set: { definitions } });
      if (!view.hand.includes("B082") || !view.legal.includes("meeting_place")) continue;
      view = await api("/api/play", { space: "meeting_place", detail: { PlayMinor: { card_id: "B082" } } });
      assert.ok(view.public.players[0].played_cards.includes("B082"));
      for (let step = 0; step < 10 && !view.harvest; step++) {
        assert.equal(view.decision, null, "no card choice before the normal harvest");
        const food = [...foodSpaces].filter(space => view.legal.includes(space)).sort((a, b) => {
          const quantity = space => view.public.accumulations[space] ?? (space === "day_laborer" ? 2 : 1);
          return quantity(b) - quantity(a);
        });
        const space = food[0] ?? safeSpaces.find(space => view.legal.includes(space));
        assert.ok(space, `ordinary resource action unavailable at R${view.public.round}`);
        view = await api("/api/play", { space, detail: "None" });
      }
      if (view.public.round === 4 && view.harvest?.phase === "feeding" && view.public.players[0].supply.food >= 6) {
        fixture = view;
      } else {
        misses.push(`${seed}: R${view.public.round} ${view.harvest?.phase}, food=${view.public.players[0].supply.food}`);
      }
    }
    assert.ok(fixture, `no ordinary R4 fixture with enough food: ${misses.join("; ")}`);

    async function clickAndRead(path, click) {
      const [response] = await Promise.all([
        page.waitForResponse(res => res.request().method() === "POST" && new URL(res.url()).pathname === path),
        click(),
      ]);
      assert.ok(response.ok(), await response.text());
      return response.json();
    }
    const confirmHarvest = async () => {
      await page.locator("#actions").getByRole("button", { name: "収穫の詳細を指定", exact: true }).click();
      return clickAndRead("/api/harvest", () => page.locator("#confirm").click());
    };
    const save = async () => Buffer.from((await clickAndRead("/api/save", () =>
      page.locator("#saveGame").click())).save_text);
    const load = buffer => clickAndRead("/api/load", () =>
      page.locator("#loadGame").setInputFiles({ name: "b082.json", mimeType: "application/json", buffer }));

    await page.reload();
    await page.waitForFunction(() => state?.harvest?.phase === "feeding" && state.public.round === 4);
    assert.equal((await confirmHarvest()).harvest.phase, "breeding");
    const offer = await confirmHarvest();
    assert.equal(offer.decision?.type, "asset_value_purchase");
    assert.equal(offer.harvest, null);
    await page.waitForFunction(() => state?.decision?.type === "asset_value_purchase");
    for (const label of ["木材1（食料1）", "レンガ1（食料1）", "葦1（食料2）", "石材1（食料2）", "辞退する"]) {
      const choice = page.locator("#actions").getByRole("button", { name: label, exact: true });
      await choice.waitFor({ state: "visible" });
      assert.equal(await choice.count(), 1);
    }

    const waiting = await save();
    for (const accept of [true, false]) {
      const before = await load(waiting);
      assert.deepEqual(before.decision, offer.decision);
      assert.deepEqual(before.public, offer.public);
      const after = await clickAndRead("/api/decision", () =>
        page.locator("#actions").getByRole("button", {
          name: accept ? "石材1（食料2）" : "辞退する", exact: true,
        }).click());
      assert.equal(after.public.round, 5);
      assert.equal(after.decision, null);
      const prior = before.public.players[0].supply;
      assert.deepEqual(after.public.players[0].supply, {
        ...prior, stone: prior.stone + Number(accept), food: prior.food - 2 * Number(accept),
      });
      const restored = await load(await save());
      assert.deepEqual(restored.public, after.public);
      assert.deepEqual(restored.hand, after.hand);
    }
  } finally {
    await browser.close();
  }
});
