"use strict";
const assert = require("node:assert/strict");
const {test} = require("node:test");
const h = require("./card-batch3-helpers.cjs");
const {animalCount} = require("./support/verify-batch24.cjs");

const CARD = "E138";
const count = view => animalCount(h.player(view), "sheep");
const lastWorker = view => view.public.workers_placed.reduce((a,b)=>a+b,0) + 1 ===
  view.public.work_quota.reduce((a,b)=>a+b,0);

async function reach(send, view, last) {
  for (let i=0; i<(last ? 85 : 32); i++) {
    if (view.decision || view.public.finished || view.public.round > (last ? 11 : 4)) return null;
    if (view.harvest) {
      if (!last || view.public.round >= 11) return null;
      view = await h.resolveHarvest(send, view);
      continue;
    }
    const owner = h.player(view);
    if (view.public.active_player === 0 && view.legal.includes("lessons") &&
        count(view) === 1 && owner.pastures.length === 1 && owner.pet == null &&
        (last ? [4,7,9,11].includes(view.public.round) && lastWorker(view) && (owner.supply.food ?? 0) >= 2*owner.family
              : view.public.round < 4)) return view;
    if (owner.pastures.length === 0 && view.legal.includes("fencing") && (owner.supply.wood ?? 0) >= 4) {
      view = await h.play(send,"fencing",{Fence:{pastures:[[6]]}});
      continue;
    }
    const pile = view.public.animal_accumulations?.sheep_market ?? 0;
    if (owner.pastures.length === 1 && count(view) === 0 && pile > 0 &&
        view.legal.includes("sheep_market")) {
      view = await h.play(send,"sheep_market",{Animals:{
        animal:"sheep", to_pastures:[[owner.pastures[0].id,1]], to_stables:[],
        pet:false, discard:pile-1, cook:0, to_cards:[],
      }});
      continue;
    }
    // A 2p seed need not let the rival take starting player before R4.
    // If not, build and grow by ordinary legal actions, so the third person
    // can be the actual final worker even when the human starts the round.
    if (last && owner.pastures.length === 1 && owner.family < 3) {
      const rooms=owner.farm.filter(c=>c.tile==="Room").length;
      const cells=view.detail_hints?.farm_expansion?.room_cells ?? [];
      if (rooms < 3 && view.legal.includes("farm_expansion") && cells.length &&
          (owner.supply.wood ?? 0) >= 5 && (owner.supply.reed ?? 0) >= 2) {
        view=await h.play(send,"farm_expansion",{Build:{rooms:[cells[0]],stables:[]}});
        continue;
      }
      if (rooms > owner.family && view.legal.includes("family_growth_with_room")) {
        view=await h.play(send,"family_growth_with_room");
        continue;
      }
      if (rooms < 3 && view.public.round < 10) {
        const good=(owner.supply.wood ?? 0)<5 ? "forest" :
          (owner.supply.reed ?? 0)<2 ? "reed_bank" : null;
        if (good && view.legal.includes(good)) {
          view=await h.play(send,good);
          continue;
        }
      }
    }
    const choices = owner.pastures.length === 0 && (owner.supply.wood ?? 0) < 4
      ? ["forest","day_laborer","fishing","clay_pit","reed_bank","grain_seeds","meeting_place"]
      : ["day_laborer","fishing","forest","clay_pit","reed_bank","grain_seeds","meeting_place"];
    const space = choices.find(s=>view.legal.includes(s));
    if (!space) return null;
    view = await h.play(send,space);
  }
  return null;
}

async function read(page) {
  const response=await page.request.get(h.endpoint("/api/state"));
  assert.ok(response.ok(),await response.text());
  return response.json();
}
async function load(page, raw) {
  const response=await page.request.post(h.endpoint("/api/load"),{
    headers:{"content-type":"application/json"},data:raw,
  });
  assert.ok(response.ok(),await response.text());
  return response.json();
}

for (const last of [false,true]) {
  test("E138: actual species button, " + (last ? "harvest-final doubling then separate birth" : "ordinary doubling") +
    " and canonical replay", {timeout:360000}, async t => {
    const {page,send,errors}=await h.openPage(t);
    const cardSet=await h.cardSetFor(send,2,[CARD]);
    let seed=null;
    for(let trial=1;trial<= (last ? 160 : 80);trial++){
      const initial=await h.startGame(send,2,cardSet,trial,false);
      if (!initial.hand.includes(CARD)) continue;
      if (await reach(send,initial,last)) {seed=trial;break;}
    }
    assert.ok(seed!==null,"real seeded legal farm reaches the desired timing");
    let view=await reach(send,await h.startGame(send,2,cardSet,seed,false),last);
    assert.ok(view && view.hand.includes(CARD));
    assert.equal(count(view),1);
    await h.syncPage(page);
    const play=await h.uiPlay(page,"lessons",p=>p.locator("#occupation").selectOption(CARD));
    const offer=play.view.decision;
    assert.equal(offer?.type,"e138_animal_double");
    assert.equal(offer.source_card,CARD);
    assert.deepEqual(offer.options,[["sheep",1]]);
    const old=await read(page);
    for (const bad of [
      {decision_id:offer.decision_id+1,e138_option:0},
      {decision_id:offer.decision_id,e138_option:1},
      {decision_id:offer.decision_id,cancel:true},
      {decision_id:offer.decision_id,e138_option:0,amount:99},
    ]) {
      const response=await page.request.post(h.endpoint("/api/decision"),{data:bad});
      assert.equal(response.ok(),false);
      assert.deepEqual(await read(page),old);
    }
    if (!last) {
      const raw=(await send("/api/save",{})).save_text;
      const loaded=await load(page,raw);
      assert.deepEqual(loaded.decision,offer);
      await h.syncPage(page);
    }
    const done=await h.uiDecision(page,()=>page.locator("#actions button").filter({hasText:"羊1頭を得る"}).click());
    assert.deepEqual(done.payload,{decision_id:offer.decision_id,e138_option:0});
    let final=done.view;
    if(last){
      assert.equal(final.harvest?.phase,"feeding");
      assert.equal(animalCount(final.harvest.preview.players[0],"sheep"),2,
        "E138 doubles exactly before breeding");
      final=await send("/api/harvest",{feeding:{priorities:h.FEED_PRIORITIES,preserve_pairs_first:true}});
      assert.equal(final.harvest?.phase,"breeding");
      assert.equal(animalCount(final.harvest.preview.players[0],"sheep"),2);
      const sheep=final.breeding_hints.eligible.find(entry=>entry.species==="sheep");
      assert.ok(sheep);
      const destination=sheep.destinations.find(d=>d.destination!=="Discard"&&d.free_space>=1);
      assert.ok(destination,"newborn has a legal destination");
      final=await send("/api/harvest",{breeding:{births:[{species:"sheep",destination:destination.destination}],before_birth:null}});
      assert.equal(final.public.round,view.public.round+1);
      assert.equal(count(final),3,"separate ordinary breeding produces one sheep");
    } else {
      assert.equal(count(final),2);
    }
    assert.ok(h.player(final).played_cards.includes(CARD));
    assert.equal(final.decision,null);
    const saved=(await send("/api/save",{})).save_text;
    const restored=await load(page,saved);
    assert.deepEqual(restored.public,final.public);
    assert.equal((await send("/api/save",{})).save_text,saved,"canonical replay and re-save");
    assert.deepEqual(errors,[]);
  });
}
