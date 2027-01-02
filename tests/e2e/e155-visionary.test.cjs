"use strict";

// E155: controlled legal 2p deal; no state/family/room injection.
// The resource-only setup occupations are explicitly fixtures. All rooms,
// worker placements, family growth, feeding and saves use canonical actions.
// Starting seat determines starting food (2 or 3), NOT family size.
const assert = require("node:assert/strict");
const {test} = require("node:test");
const {openBrowser, client} = require("./optional-choice-helpers.cjs");
const {
  BASE, idleAction, playOccupation, saveReload,
} = require("./support/verify-batch2.cjs");
const {setupOccupation} = require("./support/verify.cjs");

const CARD = "E155";
const SETUP = "E2E_SETUP_E155";
const CPU_SETUP = "E2E_CPU_E155_";
const GROWTH = "family_growth_with_room";
const roomCount = player => player.farm.filter(c => c.tile === "Room").length;
const owner = view => view.public.players[0];
const rival = view => view.public.players[1];
const openGrowth = view => view.public.revealed.includes(GROWTH)
  && !view.public.used.includes(GROWTH);
const housed = view => roomCount(owner(view)) > owner(view).family;
const gain = setupOccupation(SETUP, {wood: 11, reed: 2, food: 30});

async function start(api, seed, definitions, ai) {
  return api("/api/new", {
    players: 2, seed, budget: 1, card_set: {definitions},
    ...(ai ? {ai} : {}),
  });
}

async function prepareDeal(api, e155, seed, fundedRival, ai) {
  const defs = ["occupation", "minor_improvement"].flatMap(kind =>
    Array.from({length: 14}, (_, i) => ({
      id: `E2E_${kind}_${i}`, kind, cost: [], points: 0,
      effects: [{Prerequisite: {rule: {minimum_round: 14}}}],
    })));
  const trial = await start(api, seed, defs, ai);
  if (trial.public.start_player !== 0) return null;
  assert.equal(owner(trial).family, 2);
  assert.equal(rival(trial).family, 2);
  assert.equal(roomCount(owner(trial)), 2);
  assert.equal(roomCount(rival(trial)), 2);
  const occupations = trial.hand.filter(id => id.startsWith("E2E_occupation_"));
  assert.equal(occupations.length, 7);
  const replacements = new Map([[occupations[0], e155], [occupations[1], gain]]);
  // Only the rival's controlled occupation hand gets legal resource-only
  // setup cards in the early-escape scenario. The CPU must actually play
  // occupations, build a room, and place a worker on Family Growth.
  if (fundedRival) {
    defs.filter(c => c.kind === "occupation" && !occupations.includes(c.id))
      .forEach((c, i) => replacements.set(c.id,
        setupOccupation(CPU_SETUP + i, {wood: 5, reed: 2, food: 8})));
  }
  return defs.map(c => replacements.get(c.id) ?? c);
}

function assertGains(before, after) {
  assert.equal(after.supply.stone, before.supply.stone + 1);
  assert.equal(after.supply.vegetable, before.supply.vegetable + 1);
  const boars = p => (p.pet === "boar" ? 1 : 0)
    + p.pastures.filter(v => v.animal === "boar").reduce((sum, v) => sum + v.quantity, 0);
  assert.equal(boars(before), 0);
  assert.equal(boars(after), 2, "both boars retained in actual housing");
  assert.ok(after.played_cards.includes(CARD));
}

// E155 really has a pair of boars, so the ordinary no-birth fixture
// helper is not applicable. Answer every authoritative breeding hint.
async function finishHarvestApi(api, view) {
  for (let step = 0; step < 12 && view.harvest; step++) {
    if (view.harvest.phase === "feeding") {
      view = await api("/api/harvest", {feeding: {
        priorities: ["stored_food", "joinery", "pottery", "basketry",
          "vegetables", "grain", "sheep", "boar", "cattle"],
        preserve_pairs_first: true, extra_crafting: [],
      }});
    } else if (view.harvest.phase === "breeding") {
      const eligible = view.breeding_hints.eligible;
      assert.ok(Array.isArray(eligible));
      view = await api("/api/harvest", {breeding: {
        births: eligible.map(({species}) => ({species, destination: "Discard"})),
      }});
    } else {
      throw new Error(`unexpected harvest phase ${view.harvest.phase}`);
    }
  }
  assert.equal(view.harvest, null, "manual harvest resolves");
  return view;
}

async function play(api, space, detail = "None") {
  return api("/api/play", {space, detail});
}

async function seek(ctx, view, mode, actual, diagnostic = () => {}) {
  const {api, page} = ctx;
  let blockedSeen = false;
  let built = false;
  let fenced = false;
  let e155Played = false;
  let setupPlayed = false;
  const abandon = reason => {
    diagnostic(reason, view.public.round, rival(view).family, roomCount(rival(view)));
    return null;
  };
  for (let step = 0; step < 180; step++) {
    if (view.harvest) {
      view = await finishHarvestApi(api, view);
      continue;
    }
    if (view.decision || view.public.finished || view.public.round > 11) return abandon("round/decision boundary");
    const round = view.public.round;
    const p = owner(view);
    if (!e155Played && fenced && view.legal.includes("lessons") && round <= 4
        && !(round === 4 && view.public.workers_placed.every((n, seat) =>
          n + (seat === 0 ? 1 : 0) === view.public.work_quota[seat]))) {
      const before = p;
      view = actual ? await playOccupation(ctx, CARD)
        : await play(api, "lessons", {PlayOccupation: {card_id: CARD}});
      assertGains(before, owner(view));
      e155Played = true;
      continue;
    }
    if (!e155Played && round > 4) return abandon("early E155 play not reached");
    if (!setupPlayed && view.legal.includes("lessons")) {
      view = actual ? await playOccupation(ctx, SETUP)
        : await play(api, "lessons", {PlayOccupation: {card_id: SETUP}});
      assert.ok(owner(view).played_cards.includes(SETUP));
      setupPlayed = true;
      continue;
    }
    if (setupPlayed && !built && roomCount(p) === 2
        && p.supply.wood >= 5 && p.supply.reed >= 2
        && view.legal.includes("farm_expansion")) {
      const cell = view.detail_hints.farm_expansion?.room_cells?.[0];
      if (Number.isInteger(cell)) {
        view = await play(api, "farm_expansion", {Build: {rooms: [cell], stables: []}});
        if (view.harvest) view = await finishHarvestApi(api, view);
        assert.equal(roomCount(owner(view)), 3, "legal construction creates third room");
        assert.equal(owner(view).supply.wood, p.supply.wood - 5);
        assert.equal(owner(view).supply.reed, p.supply.reed - 2);
        built = true;
        continue;
      }
    }
    if (setupPlayed && built && !fenced && view.legal.includes("fencing") && round <= 4) {
      const proposal = view.fence_hints?.proposals?.find(item =>
        item.occupancy == null && item.pastures.length === 1 && item.pastures[0].length === 2);
      if (proposal) {
        view = await play(api, "fencing", {Fence: {pastures: proposal.pastures}});
        if (view.harvest) view = await finishHarvestApi(api, view);
        assert.equal(owner(view).pastures.length, 1);
        assert.equal(owner(view).pastures[0].cells.length, 2);
        assert.equal(owner(view).supply.wood, p.supply.wood - 6);
        fenced = true;
        continue;
      }
    }
    if (e155Played && built && housed(view) && openGrowth(view)) {
      assert.equal(p.family, 2, "owner has not grown yet");
      const otherGrew = rival(view).family > 2;
      if (round <= 10 && !otherGrew) {
        assert.ok(!view.legal.includes(GROWTH), "E155 blocks unused housed growth");
        if (!blockedSeen && actual) {
          // Same legal board/house/worker, rejection is attributable to E155.
          const saved = (await api("/api/save", {})).save_text;
          const reply = await page.request.post(new URL("/api/play", BASE).href,
            {data: {space: GROWTH, detail: "None"}});
          assert.equal(reply.ok(), false, "blocked family growth is rejected");
          assert.match(await reply.text(), /family growth not permitted|illegal space/i);
          assert.equal((await api("/api/save", {})).save_text, saved,
            "rejection leaves canonical save unchanged");
        }
        blockedSeen = true;
      } else {
        assert.ok(view.legal.includes(GROWTH), "unblocked housed growth is legal");
        // R11 expiry must be independent of opponent growth; early escape must
        // be independent of round-11 expiry. Never silently skip either.
        if (mode === "expiry" && round === 11 && !otherGrew && blockedSeen) return view;
        if (mode === "escape" && round <= 10 && otherGrew) return view;
      }
    }
    if (mode === "expiry" && rival(view).family > 2) return abandon("rival already grew");
    if (mode === "escape" && round >= 11) return abandon("early escape not reached");
    // The expiry branch needs an independently observable counterfactual:
    // the rival actually remains at family two. Claim scarce room resources
    // with ordinary workers, rather than passively allowing the CPU to build
    // and grow. Keep / regain start player before the round-11 release.
    let action;
    if (mode === "expiry" && (round === 10 || view.public.start_player !== 0)
        && view.legal.includes("meeting_place")) {
      action = ["meeting_place", "None"];
    } else if (mode === "expiry" && view.legal.includes("reed_bank")) {
      action = ["reed_bank", "None"];
    } else if (mode === "expiry" && view.legal.includes("forest")) {
      action = ["forest", "None"];
    } else {
      action = idleAction(view);
    }
    if (!action) return abandon("no quiet action");
    view = await play(api, action[0], action[1]);
  }
  return abandon("step limit");
}

for (const mode of ["expiry", "escape"]) {
  test(`E155: legal housed growth ${mode === "expiry" ? "blocked then R11 expiry" : "unlocked by rival's actual growth"}`, {
    timeout: 420000,
  }, async t => {
    const {page, errors} = await openBrowser(t, {deferLoad: true});
    const ctx = {page, errors, ...client(page)};
    const {api} = ctx;
    const baseline = await api("/api/new", {players: 2, seed: 1, budget: 1, preset: "implemented"});
    const e155 = baseline.card_definitions.find(card => card.id === CARD);
    assert.ok(e155, "production E155 definition");
    let chosen = null;
    const blockers = {};
    const record = (reason, round, family, rooms) => {
      const key = `${reason}:R${round}/family${family}/rooms${rooms}`;
      blockers[key] = (blockers[key] || 0) + 1;
    };
    // Keep the already proven early-escape scenario on the default CPU.
    // MCTS budget 1 is an existing supported CPU path, not a state mutation.
    for (const ai of mode === "expiry" ? ["mcts", null] : [null]) {
      for (let seed = 1; seed <= 96 && !chosen; seed++) {
        const definitions = await prepareDeal(api, e155, seed, mode === "escape", ai);
        if (!definitions) continue;
        const dealt = await start(api, seed, definitions, ai);
        if (!dealt.hand.includes(CARD) || !dealt.hand.includes(SETUP)) continue;
        const reached = await seek(ctx, dealt, mode, false, record);
        if (reached) chosen = {seed, definitions, ai};
      }
      if (chosen) break;
    }
    assert.ok(chosen, `a legal controlled deal must reach the actual ${mode} condition: ${JSON.stringify(blockers)}`);
    t.diagnostic(`E155 ${mode}: legal seed=${chosen.seed}, ai=${chosen.ai || "default"}`);
    let view = await start(api, chosen.seed, chosen.definitions, chosen.ai);
    assert.equal(owner(view).family, 2);
    assert.equal(rival(view).family, 2);
    view = await seek(ctx, view, mode, true);
    assert.ok(view, "chosen legal history must reproduce the required state");
    const round = view.public.round;
    assert.equal(owner(view).family, 2);
    assert.ok(housed(view) && openGrowth(view));
    if (mode === "expiry") {
      assert.equal(round, 11);
      assert.equal(rival(view).family, 2);
    } else {
      assert.ok(round <= 10);
      assert.ok(rival(view).family > 2);
      assert.ok(roomCount(rival(view)) >= 3, "rival actually built housing");
    }
    await ctx.reload();
    await ctx.openSpace(GROWTH);
    const result = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
    assert.ok(result.ok, result.text);
    view = result.view;
    if (view.harvest) view = await finishHarvestApi(api, view);
    assert.equal(owner(view).family, 3, "real Web growth creates third family member");
    const saved = (await api("/api/save", {})).save_text;
    await saveReload(ctx, loaded => {
      assert.deepEqual(loaded.public, view.public);
      assert.ok(owner(loaded).played_cards.includes(CARD));
      assert.equal(owner(loaded).family, 3);
    });
    assert.equal((await api("/api/save", {})).save_text, saved);
    assert.deepEqual(errors, []);
  });
}
