"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  animalCount, driveUntil, idle, playMinor, playOccupation, richOccupation, start,
} = require("./support/verify-batch24.cjs");

const {BASE, loadSaveText} = require("./support/verify-batch2.cjs");
const owner = view => view.public.players[0];
const holding = p => p.card_animal_holdings.find(h=>h.card_id==="E084");
const url = p=>new URL(p,BASE).href;
const FEED = {
  priorities: ["stored_food", "joinery", "pottery", "basketry", "vegetables", "grain", "sheep", "boar", "cattle"],
  preserve_pairs_first: false,
  extra_crafting: [],
};

// E084 ドリーの母 (Dolly's Mother): free minor improvement, prerequisite 1
// sheep, 1 printed point. During harvest breeding, 1 sheep is enough to breed,
// and this card can hold 1 sheep.
test("E084: one sheep can breed and the newborn can be placed on the card", {
  timeout: 300000,
}, async t => {
  const ctx = await start(t, {
    players: 2,
    cardIds: ["E084", "E2E_SETUP_E084", "E2E_SETUP_E084_SHEEP"],
    definitions: {
      E2E_SETUP_E084: richOccupation("E2E_SETUP_E084"),
      E2E_SETUP_E084_SHEEP: {
        id: "E2E_SETUP_E084_SHEEP", kind: "occupation", cost: [], points: 0,
        effects: [{OnPlayGainAnimal: {animal: "sheep", amount: 1}}],
      },
    },
  });
  const {api, page, errors} = ctx;
  let view = await driveUntil(api, ctx.view,
    v => v.legal.includes("lessons") && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && !v.decision && v.hand.includes("E2E_SETUP_E084"),
    idle, 400);
  view = await playOccupation(ctx, "E2E_SETUP_E084");
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.active_player === 0 &&
      !v.decision && !v.harvest && v.hand.includes("E2E_SETUP_E084_SHEEP"),
    idle, 700);
  view = await playOccupation(ctx, "E2E_SETUP_E084_SHEEP");
  assert.equal(animalCount(owner(view), "sheep"), 1, "one sheep is in the farm");

  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.active_player === 0 &&
      !v.decision && !v.harvest && v.hand.includes("E084"),
    idle, 700);
  view = await playMinor(ctx, "E084");
  assert.ok(owner(view).played_cards.includes("E084"));
  assert.equal(view.standings.scores[0].categories.cards, 1, "printed 1 point");
  assert.equal(owner(view).sheep_breeding_requirement, 1, "one sheep is enough to breed");

  async function reachBreeding(v){
    for(let step=0;step<120&&!v.harvest;step++){
      assert.equal(v.decision,null);
      assert.equal(v.public.finished,false);
      const space=["day_laborer","fishing","forest","clay_pit","grain_seeds","reed_bank","resource_market",
        "western_quarry","eastern_quarry"].find(x=>v.legal.includes(x));
      assert.ok(space,"legal non-animal pacing action");
      v=await api("/api/play",{space,detail:"None"});
    }
    assert.equal(v.harvest?.phase,"feeding");
    const next=await api("/api/harvest",{feeding:FEED});
    assert.equal(next.harvest?.phase,"breeding");
    return next;
  }
  async function openBreeding(){
    await ctx.reload();
    await page.waitForFunction(()=>state?.harvest?.phase==="breeding"&&!busy);
    await page.getByRole("button",{name:"収穫の詳細を指定",exact:true}).click();
    return page.locator("#birth_sheep");
  }
  async function stateView(){
    const response=await page.request.get(url("/api/state"));
    assert.ok(response.ok(),await response.text());return response.json();
  }
  async function commitBirth(selector,destination){
    await page.locator("#birth_sheep").selectOption(selector);
    const [request,result]=await Promise.all([
      page.waitForRequest(r=>new URL(r.url()).pathname==="/api/harvest"&&r.method()==="POST"),
      ctx.uiPost("/api/harvest",()=>page.locator("#confirm").click()),
    ]);
    assert.equal(result.ok,true,result.text);
    assert.deepEqual(request.postDataJSON().breeding.births,[{species:"sheep",destination}]);
    return result.view;
  }
  async function replay(v){
    const saved=(await api("/api/save",{})).save_text;
    const loaded=await loadSaveText(ctx,saved);
    assert.deepEqual(loaded.public,v.public);
    assert.equal((await api("/api/save",{})).save_text,saved,"identical canonical re-save");
  }

  let current=await reachBreeding(view);
  const before=current.harvest.preview.players[0];
  assert.equal(animalCount(before,"sheep"),1,"exactly one sheep before real breeding");
  assert.deepEqual(holding(before).animals,[]);
  const hint=current.breeding_hints.eligible.find(entry=>entry.species==="sheep");
  assert.ok(hint,"one sheep qualifies");
  assert.ok(hint.destinations.some(entry=>entry.destination?.Card==="E084"&&entry.free_space===1));
  const field=await openBreeding();
  assert.equal(await field.locator('option[value="Card:E084"]').count(),1);
  assert.match(await field.locator('option[value="Card:E084"]').textContent(),/ドリーの母|E084/);
  let finished=await commitBirth("Card:E084",{Card:"E084"});
  assert.equal(finished.public.round,current.public.round+1);
  assert.equal(animalCount(owner(finished),"sheep"),2);
  assert.deepEqual(holding(owner(finished)).animals,["sheep"],"newborn is actually kept on E084");
  await replay(finished);

  // The next harvest has two sheep, but the card's capacity is already full.
  // The actual hint and rendered choice must both omit it, and an injected
  // full-card birth must be rejected without changing the staged state.
  current=await reachBreeding(finished);
  assert.equal(animalCount(current.harvest.preview.players[0],"sheep"),2);
  assert.deepEqual(holding(current.harvest.preview.players[0]).animals,["sheep"]);
  assert.ok(!current.breeding_hints.eligible.find(e=>e.species==="sheep")
    .destinations.some(d=>d.destination?.Card==="E084"));
  const full=await openBreeding();
  assert.equal(await full.locator('option[value="Card:E084"]').count(),0);
  const old=await stateView();
  const invalid=await page.request.post(url("/api/harvest"),{data:{
    breeding:{births:[{species:"sheep",destination:{Card:"E084"}}],before_birth:null},
  }});
  assert.equal(invalid.ok(),false);
  assert.match(await invalid.text(),/cannot place newborn on card E084|card.*capacity|カード.*収容/i);
  assert.deepEqual(await stateView(),old,"full card rejection is atomic");
  finished=await commitBirth("Discard","Discard");
  assert.equal(finished.public.round,current.public.round+1);
  assert.equal(animalCount(owner(finished),"sheep"),2);
  assert.deepEqual(holding(owner(finished)).animals,["sheep"]);
  await replay(finished);
  assert.deepEqual(errors, []);
});
