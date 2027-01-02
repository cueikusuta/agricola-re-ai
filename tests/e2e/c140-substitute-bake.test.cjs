"use strict";
const { test } = require("node:test");
const assert = require("node:assert/strict");
const {connectBrowser} = require("./support/browser.cjs");

const base = process.env.AGRICOLA_WEB_URL || "http://127.0.0.1:8787/";
const fallbackSpaces = [
  "clay_pit",
  "hollow",
  "day_laborer",
  "fishing",
  "forest",
  "grove",
  "reed_bank",
  "grain_seeds",
  "resource_market",
];

test("C140 substitute Bake Bread gates on owned baking facility and supports accept/decline in Web UI", async () => {
  const browser = await connectBrowser({ channel: "chrome", headless: true });
  try {
    const page = await browser.newPage({ locale: "ja-JP" });
    await page.goto(base);
    await page.waitForFunction(() => !!state && !busy);

    async function post(path, data) {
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
    const save = async () => Buffer.from((await post("/api/save", {})).save_text);
    const load = buffer => uiPost("/api/load", () => page.locator("#loadGame").setInputFiles({
      name: "c140-substitute-bake.json", mimeType: "application/json", buffer,
    }));
    async function finishHarvest(view) {
      await page.reload();
      await page.waitForFunction(phase => state?.harvest?.phase === phase && !busy, view.harvest.phase);
      while (view.harvest) {
        await page.locator("#actions").getByRole("button", { name: "収穫の詳細を指定" }).click();
        view = await uiPost("/api/harvest", () => page.locator("#confirm").click());
      }
      return view;
    }

    const standard = await post("/api/new", { players: 3, seed: 42, budget: 1, preset: "implemented" });
    const c140 = standard.card_definitions.find(card => card.id === "C140");
    assert.ok(c140, "use C140 from the actual 3-player card pool");
    function filler(kind, index) {
      return {
        id: `C140_${kind}_${index}`,
        kind,
        cost: [],
        points: 0,
        effects: [{ Prerequisite: { rule: { minimum_round: 14 } } }],
      };
    }
    const minors = Array.from({ length: 21 }, (_, i) => filler("minor_improvement", i));
    const card_set = {
      definitions: [
        c140,
        ...Array.from({ length: 20 }, (_, i) => filler("occupation", i)),
        ...minors,
      ],
    };
    const reset = seed => post("/api/new", { players: 3, seed, budget: 1, card_set });
    let view, seed;
    for (let candidate = 1; candidate <= 96; candidate++) {
      const start = await reset(candidate);
      if (
        start.hand.includes("C140") &&
        start.legal.includes("lessons") &&
        start.detail_hints?.lessons?.occupations?.includes("C140")
      ) {
        seed = candidate;
        view = start;
        break;
      }
    }
    assert.ok(view, "find an ordinary 3-player deal with C140 in the human hand");
    const ordinaryMinor = minors.find(card => view.hand.includes(card.id));
    assert.ok(ordinaryMinor);
    ordinaryMinor.effects = [];
    view = await reset(seed);

    // Play C140 on Lessons: human now holds C140 + 1 grain, but NO baking improvement.
    view = await post("/api/play", {
      space: "lessons",
      detail: { PlayOccupation: { card_id: "C140" } },
    });
    assert.ok(view.public.players[0].played_cards.includes("C140"));
    assert.equal(view.public.players[0].supply.grain, 1);

    // Advance if needed until Meeting Place is open while human still owns no oven.
    for (let step = 0; step < 8 && !view.legal.includes("meeting_place"); step++) {
      if (view.harvest) {
        view = await finishHarvest(view);
        continue;
      }
      const space = fallbackSpaces.find(id => view.legal.includes(id));
      assert.ok(space, "ordinary setup placement is legal");
      view = await post("/api/play", { space, detail: "None" });
    }
    assert.ok(view.legal.includes("meeting_place"), "Meeting Place is open without an oven");
    assert.equal(view.public.players[0].improvements.length, 0);
    assert.ok(!view.detail_hints?.meeting_place?.c140_substitute_bake_bread);

    // Browser UI check 1: without a baking facility, #c140Action must NOT be offered.
    await page.reload();
    await page.waitForFunction(() => !!state && !busy);
    await page.locator('#actions button[data-space="meeting_place"]').click();
    await page.locator("#editor").waitFor({ state: "visible" });
    assert.equal(await page.locator("#c140Action").count(), 0, "no C140 bake selector without a baking facility");
    await page.locator("#cancel").click();

    // Gather clay and buy Fireplace2 or Fireplace3, then reach Meeting Place with grain >= 1.
    const total = xs => xs.reduce((a, b) => a + b, 0);
    const hasFireplace = p =>
      p.improvements.includes("fireplace2") || p.improvements.includes("fireplace3");
    const readyForMeetingSubstitute = current => {
      const p = current.public;
      const lastHarvestWorker =
        [4, 7, 9, 11, 13, 14].includes(p.round) &&
        total(p.workers_placed) + 1 === total(p.work_quota);
      return (
        hasFireplace(p.players[0]) &&
        p.players[0].supply.grain >= 1 &&
        current.legal.includes("meeting_place") &&
        current.detail_hints?.meeting_place?.c140_substitute_bake_bread === true &&
        !lastHarvestWorker
      );
    };

    for (let step = 0; step < 30 && !readyForMeetingSubstitute(view); step++) {
      if (view.harvest) {
        view = await finishHarvest(view);
        continue;
      }
      assert.equal(view.decision, null, "no auxiliary card decision expected");
      const player = view.public.players[0];
      const market = view.public.improvement_market;
      if (!hasFireplace(player) && view.legal.includes("major_improvement")) {
        if (market.includes("fireplace2") && player.supply.clay >= 2) {
          view = await post("/api/play", {
            space: "major_improvement",
            detail: { BuyWithMode: { improvement: "fireplace2", instant_baking: [], mode: "Pay" } },
          });
          continue;
        }
        if (market.includes("fireplace3") && player.supply.clay >= 3) {
          view = await post("/api/play", {
            space: "major_improvement",
            detail: { BuyWithMode: { improvement: "fireplace3", instant_baking: [], mode: "Pay" } },
          });
          continue;
        }
      }
      const priority = [
        ...(!hasFireplace(player) && player.supply.clay < 3 ? ["clay_pit", "hollow"] : []),
        ...(player.supply.grain < 1 ? ["grain_seeds"] : []),
        ...(player.supply.food < 4 ? ["day_laborer", "fishing"] : []),
        ...fallbackSpaces,
      ];
      const space = priority.find(id => view.legal.includes(id));
      assert.ok(space, "ordinary setup placement is legal");
      view = await post("/api/play", { space, detail: "None" });
    }
    assert.ok(readyForMeetingSubstitute(view), "reach Meeting Place with C140 + Fireplace + grain");

    const fixture = await save();
    await page.reload();
    await page.waitForFunction(() => !!state && !busy);

    async function openMeetingPlace() {
      await page.locator('#actions button[data-space="meeting_place"]').click();
      await page.locator("#editor").waitFor({ state: "visible" });
    }

    // Browser UI check 2: accept C140 substitute Bake Bread on Meeting Place.
    const beforeAccept = await load(fixture);
    await openMeetingPlace();
    assert.ok(await page.locator("#c140Action").isVisible());
    assert.equal(await page.locator("#c140Action").inputValue(), "minor");
    assert.ok(await page.locator("#minor").isVisible());
    await page.locator("#c140Action").selectOption("bake");
    assert.ok(await page.locator("#typedBakingFields").isVisible());
    await page.locator("#typedBake0").fill("1");
    assert.equal(await page.locator("#minor").isVisible(), false, "minor picker hides when C140 bake is selected");
    const afterAccept = await uiPost("/api/play", () => page.locator("#confirm").click());
    assert.equal(
      afterAccept.public.players[0].supply.grain,
      beforeAccept.public.players[0].supply.grain - 1
    );
    assert.equal(
      afterAccept.public.players[0].supply.food,
      beforeAccept.public.players[0].supply.food + 2
    );
    const settledAccept = afterAccept.harvest ? await finishHarvest(afterAccept) : afterAccept;
    assert.deepEqual((await load(await save())).public, settledAccept.public);

    // Browser UI check 3: decline C140 substitute and play ordinary minor on Meeting Place.
    const beforeDecline = await load(fixture);
    await openMeetingPlace();
    assert.equal(await page.locator("#c140Action").inputValue(), "minor");
    await page.locator("#minor").selectOption(ordinaryMinor.id);
    const afterDecline = await uiPost("/api/play", () => page.locator("#confirm").click());
    assert.ok(afterDecline.public.players[0].played_cards.includes(ordinaryMinor.id));
    assert.equal(
      afterDecline.public.players[0].supply.grain,
      beforeDecline.public.players[0].supply.grain
    );
    if (afterDecline.harvest) await finishHarvest(afterDecline);
  } finally {
    await browser.close();
  }
});
