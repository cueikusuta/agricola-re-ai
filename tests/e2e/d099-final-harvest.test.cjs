"use strict";

const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const {gunzipSync} = require("node:zlib");
const {test} = require("node:test");
const {chromium} = require("playwright-core");

const origin = process.env.AGRICOLA_WEB_URL || "http://127.0.0.1:8787/";
const chromeBin = process.env.AGRICOLA_CHROME_BIN;
const fixtures = JSON.parse(gunzipSync(fs.readFileSync(path.join(__dirname, "fixtures", "d099-web-saves.json.gz"))));

async function checked(response) {
  assert.ok(response.ok(), await response.text());
  return response.json();
}
function post(page, endpoint, data) {
  return page.request.post(new URL(endpoint, origin).href, {data});
}
function responseFor(page, endpoint) {
  return page.waitForResponse(response => new URL(response.url()).pathname === endpoint
    && response.request().method() === "POST");
}
async function load(page, save) {
  await page.waitForFunction(() => !busy);
  const sent = responseFor(page, "/api/load");
  await page.locator("#loadGame").setInputFiles({
    name:"d099-actual-replay.json", mimeType:"application/json", buffer:Buffer.from(save),
  });
  const state = await checked(await sent);
  await page.waitForFunction(() => !busy);
  return state;
}
async function click(page, element, endpoint) {
  const sent = responseFor(page, endpoint);
  await element.click();
  const state = await checked(await sent);
  await page.waitForFunction(() => !busy);
  return state;
}
async function save(page) {
  return (await checked(await post(page, "/api/save", {}))).save_text;
}


async function cpuLastSave(browser) {
  const page = await browser.newPage();
  try {
    await page.goto(origin);
    await page.waitForFunction(() => !!state && !busy);
    const standard = await checked(await post(page, "/api/new", {
      players: 2, seed: 42, budget: 1, preset: "implemented",
    }));
    const occupation = standard.card_definitions.find(card => card.id === "D099");
    assert.ok(occupation, "use the real D099 definition");
    const filler = (kind, index) => ({
      id: `D099_FIXTURE_${kind}_${index}`, kind, cost: [], points: 0,
      effects: [{ Prerequisite: { rule: { minimum_round: 14 } } }],
    });
    const card_set = { definitions: [
      occupation,
      ...Array.from({ length: 13 }, (_, i) => filler("occupation", i)),
      ...Array.from({ length: 14 }, (_, i) => filler("minor_improvement", i)),
    ] };
    const resources = ["clay_pit", "day_laborer", "fishing", "grain_seeds", "forest", "reed_bank"];
    let attempted = 0;
    for (let seed = 1; seed <= 32 && attempted < 4; seed++) {
      let view = await checked(await post(page, "/api/new", {
        players: 2, seed, budget: 1, card_set,
      }));
      if (view.public.start_player !== 0 || !view.hand.includes("D099") || !view.legal.includes("lessons")) continue;
      attempted++;
      view = await checked(await post(page, "/api/play", {
        space: "lessons", detail: { PlayOccupation: { card_id: "D099" } },
      }));
      assert.ok(view.public.players[0].played_cards.includes("D099"));
      // Hold the start player with ordinary Meeting Place placements and
      // keep two people: the CPU then gets the final placement in R14.
      for (let step = 0; step < 40 && !view.public.finished; step++) {
        if (view.decision?.type === "final_harvest_bonus") {
          if (view.public.active_player !== 1) break;
          assert.equal(view.public.round, 14);
          assert.equal(view.public.round_placement_history.records.at(-1).player, 1);
          assert.equal(view.decision.player, 0);
          assert.equal(view.decision.maximum, 2);
          assert.equal(view.public.players[0].feeding_phases_completed, 6);
          return await save(page);
        }
        assert.equal(view.decision, null, "no unrelated card choice expected");
        if (view.harvest) {
          await page.reload();
          await page.waitForFunction(phase => state?.harvest?.phase === phase && !busy, view.harvest.phase);
          while (view.harvest) {
            await page.getByRole("button", { name: "収穫の詳細を指定", exact: true }).click();
            view = await click(page, page.locator("#confirm"), "/api/harvest");
          }
          continue;
        }
        const priority = view.public.players[0].supply.clay < 2
          ? ["clay_pit", "meeting_place", ...resources] : ["meeting_place", ...resources];
        const space = priority.find(value => view.legal.includes(value));
        assert.ok(space, "select an ordinary legal fixture action");
        view = await checked(await post(page, "/api/play", { space, detail: "None" }));
      }
    }
    assert.fail(`Could not generate a real D099 pending save after a CPU final placement (${attempted} deals)`);
  } finally { await page.close(); }
}

test("D099 offers the owner a final harvest clay payment", async t => {
  const browser = await chromium.launch({
    ...(chromeBin ? {executablePath:chromeBin} : {channel:"chrome"}), headless:true,
  });
  t.after(() => browser.close());
  let currentCpuLast;
  for (const [tag, count] of [["human_last", 2], ["cpu_last_pending", 0], ["cpu_last_pending", 1]]) {
    if (tag === "cpu_last_pending" && !currentCpuLast) currentCpuLast = await cpuLastSave(browser);
    await t.test(`${tag}, choose ${count}`, async () => {
      const page = await browser.newPage();
      try {
        await page.goto(origin);
        let view = await load(page, tag === "human_last" ? fixtures.human_last.save : currentCpuLast);
        if (tag === "human_last") {
          const space = fixtures.human_last.space;
          const tile = page.locator(`#actions button[data-space="${space}"]`);
          for (let p=0; p<8 && !await tile.isVisible(); p++) {
            await page.locator("#actionNav").getByRole("button",{name:"次へ",exact:true}).click();
          }
          await tile.click();
          view = await click(page,page.locator("#confirm"),"/api/play");
          assert.equal(view.harvest.phase,"feeding");
          assert.equal(view.decision,null);
          for (const phase of ["breeding",null]) {
            await page.getByRole("button",{name:"収穫の詳細を指定",exact:true}).click();
            view = await click(page,page.locator("#confirm"),"/api/harvest");
            assert.equal(view.harvest?.phase ?? null,phase);
          }
        } else {
          assert.equal(view.public.active_player,1);
        }
        assert.equal(view.public.finished,false);
        assert.equal(view.decision.type,"final_harvest_bonus");
        assert.equal(view.decision.maximum,2);
        assert.equal(view.decision.player,0);
        assert.equal(view.public.players[0].feeding_phases_completed,6);
        const before = await save(page);
        const id = view.decision.decision_id;
        for (const bad of [
          {decision_id:id,count:3}, {decision_id:id+1,count}, {decision_id:id,count,cancel:true},
          {decision_id:id,count:-1}, {decision_id:id,confirmed:true},
        ]) {
          assert.equal((await post(page,"/api/decision",bad)).ok(),false);
          assert.equal(await save(page),before);
        }
        const restored = await load(page,before);
        assert.deepEqual(restored.decision,view.decision);
        const done = await click(page,page.locator(`#finalHarvestBonus${count}`),"/api/decision");
        assert.equal(done.public.finished,true);
        assert.equal(done.public.players[0].supply.clay,view.public.players[0].supply.clay-count);
        assert.equal(done.public.players[0].bonus_points ?? 0,count);
        assert.deepEqual(done.public.players[1],view.public.players[1]);
        assert.equal((await post(page,"/api/decision",{decision_id:id,count})).ok(),false);
        const saved = await save(page);
        assert.equal((await load(page,saved)).public.finished,true);
        assert.equal(await save(page),saved);
      } finally {
        await page.close();
      }
    });
  }
});
