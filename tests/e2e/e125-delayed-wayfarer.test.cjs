"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {driveUntil, idle, start} = require("./support/verify-batch25.cjs");
const {loadSaveText} = require("./support/verify-batch2.cjs");

// Dedicated ordinary Lessons resource choice. The existing temporary-worker
// quota approximation is not a proof of the printed post-all-placement window.
for (const [option, good] of ["wood", "clay", "reed", "stone"].entries()) {
  test(`E125: ordinary Lessons explicitly chooses ${good} and replays`, {
    timeout: 240000,
  }, async t => {
    const ctx = await start(t, {players: 2, cardIds: ["E125"]});
    const {api, page, errors} = ctx;
    let view = await driveUntil(api, ctx.view, v =>
      v.legal.includes("lessons") && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && !v.decision && !v.harvest &&
      v.hand.includes("E125"), idle, 100);
    const round = view.public.round;
    const before = view.public.players[0];
    const quotaBefore = [...view.public.work_quota];
    const save = (await api("/api/save", {})).save_text;
    const reject = await page.request.post(new URL("/api/play", page.url()).href, {
      data: {space: "lessons", detail: {PlayOccupation: {card_id: "E125"}}},
    });
    assert.equal(reject.ok(), false);
    assert.match(await reject.text(), /card requires a choice/i);
    assert.equal((await api("/api/save", {})).save_text, save);

    await ctx.reload();
    await ctx.openSpace("lessons");
    await page.locator("#occupation").selectOption("E125");
    const picker = page.locator("#e125Gain");
    assert.equal(await picker.isVisible(), true);
    assert.deepEqual(await picker.locator("option").evaluateAll(opts => opts.map(o => o.value)),
      ["", "0", "1", "2", "3"]);
    assert.equal(await picker.inputValue(), "");
    await picker.selectOption(String(option));
    const [sent, played] = await Promise.all([
      page.waitForRequest(r => r.method() === "POST" && new URL(r.url()).pathname === "/api/play"),
      ctx.uiPost("/api/play", () => page.locator("#confirm").click()),
    ]);
    assert.equal(played.ok, true, played.text);
    assert.deepEqual(sent.postDataJSON().detail, {PlayOccupationChoice: {card_id: "E125", option}});
    view = played.view;
    assert.equal(view.public.round, round);
    const after = view.public.players[0];
    assert.ok(after.played_cards.includes("E125"));
    assert.equal(view.hand.includes("E125"), false);
    for (const material of ["wood", "clay", "reed", "stone"]) {
      assert.equal(after.supply[material] ?? 0,
        (before.supply[material] ?? 0) + Number(material === good), material);
    }
    assert.equal(after.family, before.family);
    assert.equal(view.public.work_quota[0], quotaBefore[0] + 1);
    assert.equal(view.public.work_quota[1], quotaBefore[1]);
    assert.match(JSON.stringify(view.public.temporary_workers), /E125/);
    const committed = (await api("/api/save", {})).save_text;
    const loaded = await loadSaveText(ctx, committed);
    assert.deepEqual(loaded.public, view.public);
    assert.equal((await api("/api/save", {})).save_text, committed);
    assert.deepEqual(errors, []);
  });
}
