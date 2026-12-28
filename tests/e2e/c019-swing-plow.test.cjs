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

function c019Tiles(view) {
  const cards = view.public.card_accumulations?.["0"] ?? view.public.card_accumulations?.[0] ?? {};
  return cards.C019?.food ?? 0;
}

test("C019: Chromium offers 0/1/2 extra fields and rejects a third", async t => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), "agricola-c019-e2e-"));
  t.after(() => fs.rmSync(dir, {recursive: true, force: true}));
  execFileSync("cargo", ["test", "c019_fixture_for_browser"], {
    cwd: path.resolve(__dirname, "../.."),
    env: {...process.env, AGRICOLA_C019_FIXTURE_DIR: dir},
    stdio: "inherit",
    timeout: 240_000,
  });
  const fixture = path.join(dir, "before-plow.json");
  // Preserve 64-bit seeds by embedding the engine save without parsing it in JS.
  const game = fs.readFileSync(fixture, "utf8");
  fs.writeFileSync(fixture, `{"format":"agricola-web-save","schema_version":1,"game":${game}}`);
  const browser = await chromium.launch({
    ...(chrome ? {executablePath: chrome} : {channel: "chrome"}),
    headless: true,
  });
  t.after(() => browser.close());

  for (const [mode, chosen] of [["decline", 0], ["one", 1], ["two", 2]]) {
    await t.test(mode, async () => {
      const page = await browser.newPage({locale: "ja-JP", viewport: {width: 410, height: 760}});
      try {
        await page.goto(base);
        await page.waitForFunction(() => state !== null && !busy);
        await postFrom(page, "/api/load", () =>
          page.locator("#loadGame").setInputFiles(fixture));
        // The Web session stages the plow choice when the player submits Farmland.
        const farmland = page.locator('#actions button[data-space="farmland"]');
        for (let i = 0; i < 8 && !await farmland.isVisible(); i++) {
          await page.locator("#actionNav").getByRole("button", {name: "次へ", exact: true}).click();
        }
        await farmland.click();
        await page.locator("#cell").fill("7");
        const initial = await postFrom(page, "/api/play", () => page.locator("#confirm").click());
        assert.equal(initial.decision?.type, "farmland_plow");
        assert.equal(initial.decision?.source_card, "C019");
        assert.equal(initial.decision?.amount, 2);
        assert.equal(c019Tiles(initial), 4);
        const boxes = page.locator("#actions input[type=checkbox]");
        assert.ok(await boxes.count() >= 2);
        const accept = page.getByRole("button", {name: "選んだマスを耕す", exact: true});
        if (mode === "decline") {
          const after = await postFrom(page, "/api/decision", () =>
            page.getByRole("button", {name: "辞退する", exact: true}).click());
          assert.equal(after.decision, null);
        } else {
          if (await boxes.count() >= 3) {
            await boxes.nth(0).check();
            await boxes.nth(1).check();
            await boxes.nth(2).check();
            assert.equal(await accept.isDisabled(), true, "a third field is not allowed");
            await boxes.nth(2).uncheck();
            await boxes.nth(1).uncheck();
          }
          if (mode === "one") {
            await boxes.nth(0).check();
            assert.equal(await accept.isDisabled(), false, "one of two is legal for C019");
          } else {
            await boxes.nth(0).check();
            await boxes.nth(1).check();
            assert.equal(await accept.isDisabled(), false);
          }
          const after = await postFrom(page, "/api/decision", () => accept.click());
          assert.equal(after.decision, null);
        }
        const finalView = await (await page.request.get(new URL("/api/state", base).href)).json();
        assert.equal(c019Tiles(finalView), 4 - chosen);
      } finally {
        await page.close();
      }
    });
  }
});
