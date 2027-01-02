"use strict";

const {test} = require("node:test");
const {runDelivery} = require("./support/d040-d041-delivery.cjs");

for (const late of [false, true]) {
  test("D040: " + (late ? "R14 no future markers" : "actual alternating clay/boar, capacity and replay"),
    {timeout: 360000}, t => runDelivery(t, {card: "D040", good: "clay", animal: "boar", late}));
}
