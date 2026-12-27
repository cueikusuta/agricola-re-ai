"use strict";

const assert = require("node:assert/strict");
const {execFileSync} = require("node:child_process");
const fs = require("node:fs");
const os = require("node:os");
const path = require("node:path");
const {test} = require("node:test");
const {chromium} = require("playwright-core");

const base = process.env.AGRICOLA_WEB_URL || "http://127.0.0.1:8787/";
const chrome = process.env.AGRICOLA_CHROME_BIN;

async function postFrom(page, route, action) {
  const waiting = page.waitForResponse(response =>
    new URL(response.url()).pathname === route && response.request().method() === "POST");
  await action();
  const response = await waiting;
  assert.equal(response.ok(), true, await response.text());
  const view = await response.json();
  await page.waitForFunction(() => !busy);
  return view;
}

function load(page, fixture) {
  return postFrom(page, "/api/load", () => page.locator("#loadGame").setInputFiles({
    name: "c016.json", mimeType: "application/json", buffer: fs.readFileSync(fixture),
  }));
}

async function save(page) {
  const response = await page.request.post(new URL("/api/save", base).href, {data: {}});
  assert.equal(response.ok(), true, await response.text());
  return (await response.json()).save_text;
}

async function play(page) {
  const tile = page.locator('#actions button[data-space="meeting_place"]');
  for (let i = 0; i < 8 && !await tile.isVisible(); ++i) {
    await page.locator("#actionNav").getByRole("button", {name: "次へ", exact: true}).click();
  }
  await tile.click();
  await page.locator("#minor").selectOption("C016");
  return postFrom(page, "/api/play", () => page.locator("#confirm").click());
}

function fences(view) { return view.public.players[0].fences.length; }
function wood(view) { return view.public.players[0].supply.wood; }

async function harvest(page, view) {
  for (const phase of ["feeding", "breeding"]) {
    assert.equal(view.harvest.phase, phase);
    await page.locator("#actions").getByRole("button", {name: "収穫の詳細を指定", exact: true}).click();
    view = await postFrom(page, "/api/harvest", () => page.locator("#confirm").click());
  }
  assert.equal(view.public.round, 5);
  assert.equal(view.harvest, null);
  return view;
}

test("C016: choose or decline immediate field-adjacent fencing in Chromium", async t => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), "agricola-c016-e2e-"));
  t.after(() => fs.rmSync(dir, {recursive: true, force: true}));
  // Run the issue's targeted Rust gate in GitHub Actions, then use the real
  // saved legal positions it produces for the browser interaction below.
  execFileSync("cargo", ["test", "c016"], {
    cwd: path.resolve(__dirname, "../.."),
    env: {...process.env, AGRICOLA_C016_FIXTURE_DIR: dir},
    stdio: "inherit", timeout: 240_000,
  });
  const browser = await chromium.launch({
    ...(chrome ? {executablePath: chrome} : {channel: "chrome"}), headless: true,
  });
  t.after(() => browser.close());

  for (const final of [false, true]) for (const accepted of [false, true]) {
    await t.test(`${final ? "final worker" : "ordinary"}: ${accepted ? "build" : "decline"}`, async () => {
      const page = await browser.newPage({locale: "ja-JP", viewport: {width: 410, height: 760}});
      try {
        await page.goto(base);
        const fixture = path.join(dir, final ? "final.json" : "normal.json");
        const initial = await load(page, fixture);
        assert.equal(initial.public.players[0].farm[2].tile.Field !== undefined, true);
        const initialWood = wood(initial);
        assert.equal(initialWood, final ? 9 : 3);
        let offer = await play(page);
        assert.equal(offer.decision.type, "c016_fences");
        assert.equal(offer.decision.source_card, "C016");
        assert.equal(offer.decision.cancellable, final);
        assert.equal(offer.harvest, null);
        assert.ok(offer.decision.hints.proposals.some(p =>
          JSON.stringify(p.pastures) === "[[3]]" && p.cost_wood === 3));
        assert.match(await page.locator("#notice").textContent(), /畑の柵.*畑に接する柵は無料/);
        if (final) {
          const id = offer.decision.decision_id;
          assert.equal(await page.locator("#saveGame").isDisabled(), true);
          const blocked = await page.request.post(new URL("/api/save", base).href, {data: {}});
          assert.equal(blocked.status(), 400);
          const cancelled = await postFrom(page, "/api/decision", () =>
            page.locator("#actions").getByRole("button", {name: "この手を取り消す", exact: true}).click());
          assert.deepEqual(cancelled.public, initial.public);
          assert.equal(cancelled.decision, null);
          offer = await play(page);
          assert.notEqual(offer.decision.decision_id, id);
        } else {
          const waiting = await save(page);
          assert.equal(await page.locator("#actions").getByRole("button", {name: "この手を取り消す", exact: true}).count(), 0);
          await page.reload();
          await page.waitForFunction(() => state?.decision?.type === "c016_fences" && !busy);
          const restored = await postFrom(page, "/api/load", () => page.locator("#loadGame").setInputFiles({
            name: "c016-waiting.json", mimeType: "application/json", buffer: Buffer.from(waiting),
          }));
          assert.deepEqual(restored.decision, offer.decision);
        }

        let after;
        if (accepted) {
          await page.locator("#c016FencesDecision").click();
          assert.equal(await page.locator("#pastures").inputValue(), "");
          await page.locator("#confirm").click();
          assert.match(await page.locator("#editorHint").textContent(), /牧場を選んでください/);
          await page.locator("#cancel").click();
          assert.equal((await page.request.get(new URL("/api/state", base).href)).ok(), true);
          assert.equal(await page.locator("#c016FencesDecision").isVisible(), true);
          await page.locator("#c016FencesDecision").click();
          await page.locator("#pastures").fill("3");
          after = await postFrom(page, "/api/decision", () => page.locator("#confirm").click());
        } else {
          after = await postFrom(page, "/api/decision", () => page.locator("#actions")
            .getByRole("button", {name: "辞退する", exact: true}).click());
        }
        assert.equal(after.decision, null);
        if (final) {
          assert.equal(after.harvest.phase, "feeding");
          assert.equal(after.harvest.preview.players[0].fences.length, accepted ? 4 : 0);
          assert.equal(after.harvest.preview.players[0].supply.wood, initialWood - (accepted ? 3 : 0));
          after = await harvest(page, after);
        }
        assert.equal(fences(after), accepted ? 4 : 0);
        assert.equal(wood(after), initialWood - (accepted ? 3 : 0));
        assert.equal(Boolean(after.public.players[0].free_field_fences_once), false);
        const saved = await save(page);
        const restored = await postFrom(page, "/api/load", () => page.locator("#loadGame").setInputFiles({
          name: "c016-finished.json", mimeType: "application/json", buffer: Buffer.from(saved),
        }));
        assert.deepEqual(restored.public, after.public);
        assert.equal(await save(page), saved);
      } finally {
        await page.close();
      }
    });
  }
});
