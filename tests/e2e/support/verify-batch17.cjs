"use strict";

const batch16 = require("./verify-batch16.cjs");

function pickFrom(spaces) {
  return view => {
    const space = spaces.find(id => view.legal.includes(id));
    return space ? [space, "None"] : null;
  };
}

module.exports = {
  ...batch16,
  pickFrom,
};
