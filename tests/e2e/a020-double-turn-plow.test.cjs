"use strict";
const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  choose,
  endpoint,
  exportSave,
  fields,
  load,
  old,
  openCard,
  preview,
  read,
  startSession,
  submit,
  unchanged,
} = require("./support/a020-double-turn-plow.cjs");

test("A020: exact early costs and explicit farm placement", async t => {
  const {p, boot, close} = await startSession();
  try {
    for (const [fixture, n] of [["normal", 0], ["normal", 1], ["normal", 2], ["final", 2]]) {
      await t.test(fixture + " " + n + " chosen fields", async () => {
        await boot();
        {
          const initial = await load(p, fixture), bytes = await exportSave(p);
          await openCard(p);
          assert.ok(await p.locator('#farmPicker [data-cell="0"]').isDisabled());
          await choose(p, n); await preview(p, true); unchanged(await read(p), initial);
          await p.locator("#cancel").click(); assert.equal(await exportSave(p), bytes);
          await openCard(p); await choose(p, n);
          let done = await submit(p, "/api/play", true);
          const expectFields = n === 0 ? [] : n === 1 ? [14] : [13, 14];
          if (fixture === "final") {
            assert.equal(initial.public.round, 4);
            assert.equal(done.harvest.phase, "feeding"); unchanged(done, initial);
            assert.deepEqual(fields(done.harvest.preview.players[0]), expectFields);
            for (const phase of ["feeding", "breeding"]) {
              assert.equal(done.harvest.phase, phase);
              await p.getByRole("button", {name: "収穫の詳細を指定", exact: true}).click();
              done = await submit(p, "/api/harvest", true);
            }
            assert.equal(done.public.round, 5);
          }
          assert.equal(done.harvest, null);
          assert.deepEqual(fields(done.public.players[0]), expectFields);
          assert.ok(done.public.players[0].played_cards.includes("A020"));
          assert.equal(initial.public.players[0].supply.grain - done.public.players[0].supply.grain, 1);
          const saved = await exportSave(p);
          unchanged(await load(p, saved, true), done);
        }
      });
    }
    await t.test("old save without A020 and missing R5 food", async () => {
      await boot();
      {
        const legacy = await load(p, old.both, true); assert.ok(!legacy.hand.includes("A020"));
        const bytes = await exportSave(p); unchanged(await load(p, bytes, true), legacy);
        const shortage = await load(p, "no_food"); assert.equal(shortage.public.round, 5);
        const frozen = await exportSave(p);
        const meeting = p.locator('#actions button[data-space="meeting_place"]');
        for (let k = 0; k < 8 && !await meeting.isVisible(); k++) {
          await p.locator("#actionNav").getByRole("button", {name: "次へ", exact: true}).click();
        }
        await meeting.click();
        assert.equal(await p.locator('#minor option[value="A020"]').count(), 0);
        await p.locator("#cancel").click();
        if ((shortage.detail_hints.meeting_place.minors || []).length) {
          assert.ok(!shortage.detail_hints.meeting_place.minors.includes("A020"));
        }
        const r = await p.request.post(endpoint("/api/play"),
          {data: {space: "meeting_place", detail: {PlayMinorWithPlow: {card_id: "A020", cells: [14]}}}});
        assert.equal(r.ok(), false);
        assert.equal(await exportSave(p), frozen);
      }
    });
  } finally {
    await close();
  }
});
