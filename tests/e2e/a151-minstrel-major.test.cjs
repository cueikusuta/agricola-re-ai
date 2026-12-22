"use strict";

const { test } = require("node:test");
const assert = require("node:assert/strict");
const { chromium } = require("playwright-core");

const base = process.env.AGRICOLA_WEB_URL || "http://127.0.0.1:8787/";
const url = path => new URL(path, base).href;
const stageOne = new Set(["major_improvement", "fencing", "grain_utilization", "sheep_market"]);
const basic = ["day_laborer", "fishing", "traveling_players", "forest", "grove", "copse",
  "hollow", "clay_pit", "reed_bank", "grain_seeds", "resource_market"];
const acts = ["A151", "A152"];
const work = (space, detail = "None") => ({ space, detail });

function available(view, space) {
  return view.legal.includes(space);
}

function openingWork(view) {
  const player = view.public.players[0];
  const availableClay = ["hollow", "clay_pit"].find(space => available(view, space));
  if (player.supply.clay < 2 && availableClay) return work(availableClay);
  // Use the previously observed natural openings before the first harvest.
  const fields = player.farm.some(slot => slot.tile?.Field?.crop === null);
  const cell = view.detail_hints?.farmland?.plow_cells?.[0];
  if (!fields && player.supply.grain && available(view, "farmland") && cell != null)
    return work("farmland", { Plow: { cell } });
  if (!player.supply.grain && available(view, "grain_seeds")) return work("grain_seeds");
  if (player.supply.wood < 4) {
    const wood = ["forest", "grove", "copse"].find(space => available(view, space));
    if (wood) return work(wood);
  }
  const space = basic.find(id => available(view, id));
  return space ? work(space) : null;
}

test("A151: copy the only vacant Major Improvement before harvest, or decline, then reload", { timeout: 125000 }, async t => {
  const browser = await chromium.launch({ channel: "chrome", headless: true });
  try {
    const page = await browser.newPage({ locale: "ja-JP" });
    await page.goto(base);
    await page.waitForFunction(() => !!state && !document.querySelector("#new").disabled);
    const api = async (path, data) => {
      const response = await page.request.post(url(path), { data });
      assert.ok(response.ok(), await response.text());
      return response.json();
    };
    const standard = await api("/api/new", { players: 4, seed: 42, budget: 1, preset: "implemented" });
    assert.ok(!standard.card_definitions.some(card => card.id === "A151"), "normal pool is unchanged");
    const nightSchool = standard.card_definitions.find(card => card.id === "A152");
    assert.ok(nightSchool, "use actual A152 definition");
    // The ordinary registry filters A151's dormant legacy effect out of the
    // deal. Use the canonical catalog definition in this isolated test deck.
    // The API deals hands; neither a hand nor a save/replay log is edited.
    const minstrel = {
      id: "A151", kind: "occupation", cost: [], points: 0,
      effects: [
        { Prerequisite: { rule: { minimum_players: 4 } } },
        { StartRoundCopyUnusedRoundSpace: { max_round: 4 } },
        { ReturningHomeCopyEffect: { max_round: 4 } },
      ],
    };
    const filler = (kind, i) => ({ id: `MINSTREL_TEST_${kind}_${i}`, kind, cost: [], points: 0,
      effects: [{ Prerequisite: { rule: { minimum_round: 14 } } }] });
    const jobs = Array.from({ length: 26 }, (_, i) => filler("occupation", i));
    const minors = Array.from({ length: 28 }, (_, i) => filler("minor_improvement", i));
    const reset = (seed, apprentice = null) => api("/api/new", {
      players: 4, seed, budget: 1, extra: true,
      card_set: { definitions: [minstrel, nightSchool,
        ...jobs.map(card => card.id === apprentice ? { ...card, effects: [] } : card), ...minors] },
    });


    const early = { minstrel_fence: "fence_plan", minstrel_grain: "grain_plan", minstrel_sheep: "sheep_plan",
      minstrel_improvement: "improvement_plan", night_school: "occupation" };
    let fixture;
    const misses = [];
    let tries = 0;
    for (const seed of [37, 77, 5, 92, 123, 136, 160, 207, 213, 218, 225, 247, 248, 256, 275, 307, 313]) {
      let view = await reset(seed);
      if (!acts.every(id => view.hand.includes(id))) continue;
      const apprentice = jobs.find(card => view.hand.includes(card.id))?.id;
      assert.ok(apprentice);
      view = await reset(seed, apprentice);
      for (let step = 0; step < 12 && view.public.round < 4; step++) {
        if (view.decision?.type === "minstrel_improvement") {
          const vacant = view.public.revealed.slice(0, 4).filter(space =>
            stageOne.has(space) && !(view.public.space_occupants?.[space] > 0));
          assert.deepEqual(vacant, ["major_improvement"]);
          assert.ok(view.public.players[0].played_cards.includes("A151"));
          const { clay } = view.public.players[0].supply;
          const available = view.decision.market.includes("fireplace2");
          if (clay >= 2 && available) {
            fixture = { view, seed };
            break;
          }
          misses.push(`seed ${seed} R${view.public.round}: clay=${clay}, Fireplace2 in market=${available}`);
        }
        if (view.decision) {
          const key = early[view.decision.type];
          assert.ok(key, `unexpected early decision ${view.decision.type}`);
          view = await api("/api/decision", { decision_id: view.decision.decision_id, [key]: null });
          continue;
        }
        const seat = view.public.players[0];
        // Official fixtures reached the R1 Major Improvement offer with zero
        // clay because both workers were used on occupations. R1 must acquire
        // the purchase materials and play A151; A152 is not needed here.
        const enoughClaySpace = ["hollow", "clay_pit"].find(space =>
          available(view, space) && (view.public.accumulations[space] ?? 0) + seat.supply.clay >= 2);
        const collectClay = view.public.round === 1 && seat.supply.clay < 2 && enoughClaySpace;
        const toPlay = view.hand.includes("A151") ? "A151" : null;
        const lessons = toPlay && ["lessons", "extra_lessons"].find(space => available(view, space));
        const action = collectClay ? work(collectClay) :
          lessons ? work(lessons, { PlayOccupation: { card_id: toPlay } }) : openingWork(view);
        assert.ok(action, `legal setup action in round ${view.public.round}`);
        view = await api("/api/play", action);
        if (collectClay) assert.ok(view.public.players[0].supply.clay >= 2,
          "collect the real printed purchase cost before using A151");
      }
      tries++;
      if (fixture) break;
    }
    assert.ok(fixture, `no affordable non-harvest Major Improvement copy in ${tries} ordinary deals: ${misses.join("; ")}`);
    const { view, seed } = fixture;
    t.diagnostic(`ordinary four-seat deal seed ${seed}, R${view.public.round}; only Major Improvement vacant`);

    const clickAndRead = async (path, click) => {
      const [response] = await Promise.all([
        page.waitForResponse(res => res.request().method() === "POST" && new URL(res.url()).pathname === path),
        click(),
      ]);
      assert.ok(response.ok(), await response.text());
      return response.json();
    };
    const save = async () => Buffer.from((await clickAndRead("/api/save", () =>
      page.locator("#saveGame").click())).save_text);
    const load = buffer => clickAndRead("/api/load", () =>
      page.locator("#loadGame").setInputFiles({ name: "a151-major.json", mimeType: "application/json", buffer }));
    // Inspect, but never modify or re-encode, the canonical save used by the UI.
    const events = bytes => JSON.parse(bytes.toString()).game.log.events;

    await page.reload();
    await page.waitForFunction(() => state?.decision?.type === "minstrel_improvement");
    const waiting = await save();
    const beforeLog = events(waiting);
    for (const accept of [true, false]) {
      const before = await load(waiting);
      assert.deepEqual(before.decision, view.decision);
      assert.deepEqual(before.public, view.public);
      let after;
      if (accept) {
        await page.locator("#actions").getByRole("button", { name: "改善を選ぶ", exact: true }).click();
        await page.locator("#buyKind").selectOption("major");
        await page.locator("#buy").selectOption("fireplace2");
        await page.locator("#mode").selectOption("Pay");
        after = await clickAndRead("/api/decision", () => page.locator("#confirm").click());
      } else {
        after = await clickAndRead("/api/decision", () =>
          page.locator("#actions").getByRole("button", { name: "辞退する", exact: true }).click());
      }
      assert.equal(after.public.players[0].improvements.includes("fireplace2"), accept);
      assert.equal(after.public.players[0].supply.clay, before.public.players[0].supply.clay - (accept ? 2 : 0));
      if (accept) assert.ok(!after.public.improvement_market.includes("fireplace2"));
      assert.equal(after.harvest, null);
      const completed = await save();
      const tail = events(completed).slice(beforeLog.length);
      assert.equal(tail[0]?.kind, "pending_resolution");
      assert.equal(tail[0]?.player, 0);
      assert.equal(tail[0]?.payload.PendingResolution.decision_id, before.decision.decision_id);
      assert.ok(!tail.some(event => event.kind === "work" && event.player === 0),
        "copying the improvement must not place a worker for the owner");
      const restored = await load(completed);
      assert.deepEqual(restored.public, after.public);
      assert.deepEqual(restored.hand, after.hand);
      assert.deepEqual(restored.decision, after.decision);
    }
  } finally {
    await browser.close();
  }
});
