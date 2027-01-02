#!/usr/bin/env node
"use strict";

// Picks the tests/e2e/*.test.cjs files a pull request needs to run.
//
// Selection is deliberately conservative: anything that is not tied to specific
// cards or changed test files (shared web code, e2e helpers, fixtures, unknown
// paths, git failures) selects the complete suite. See docs/ci-performance.md.

const {execFileSync} = require("node:child_process");
const fs = require("node:fs");
const path = require("node:path");

const defaultRoot = path.resolve(__dirname, "..");

const FULL_SHARDS = [1, 2, 3, 4];
const SELECTED_SHARDS = [1];
const LEDGER_PATH = "data/bga-card-base-ledger.csv";
const CARD_SPEC = /^data\/bga-card-specs\/([A-Ea-e]\d{3})\.json$/;
const STATIC_REQUIRE = /require\(\s*["']([^"']+)["']\s*\)/g;

// Cards whose E2E coverage lives in a shared batch file whose name carries no
// card id. tests/test_e2e_selection_inventory.py fails when unnamed coverage is
// not listed here.
const CARD_TEST_FILES = {
  B048: ["tests/e2e/card-batch1-web.test.cjs"],
  C061: ["tests/e2e/card-batch1-web.test.cjs"],
  C120: ["tests/e2e/card-batch1-web.test.cjs"],
  D108: ["tests/e2e/card-batch1-web.test.cjs"],
};

function toPosix(value) {
  return value.split(path.sep).join("/");
}

function git(rootDir, args) {
  return execFileSync("git", args, {cwd: rootDir, encoding: "utf8", stdio: ["ignore", "pipe", "pipe"]});
}

function parseArgs(argv) {
  const args = {
    rootDir: defaultRoot,
    base: null,
    head: null,
    full: null,
    changedFile: null,
    ledgerCards: null,
    prHeadSha: null,
    output: process.env.GITHUB_OUTPUT || null,
  };
  for (let i = 0; i < argv.length; i++) {
    const flag = argv[i];
    const value = argv[i + 1];
    if (flag === "--base") args.base = value, i++;
    else if (flag === "--head") args.head = value, i++;
    else if (flag === "--full") args.full = value, i++;
    else if (flag === "--changed-file") args.changedFile = value, i++;
    else if (flag === "--ledger-cards") args.ledgerCards = value, i++;
    else if (flag === "--pr-head-sha") args.prHeadSha = value, i++;
    else if (flag === "--root") args.rootDir = path.resolve(value), i++;
    else if (flag === "--github-output") args.output = value, i++;
    else throw new Error(`unknown argument: ${flag}`);
  }
  if (args.full === null && !args.changedFile && (!args.base || !args.head)) {
    throw new Error("pass --base and --head, --changed-file, or --full <reason>");
  }
  return args;
}

function listTests(rootDir) {
  return fs.readdirSync(path.join(rootDir, "tests", "e2e"))
    .filter(name => name.endsWith(".test.cjs"))
    .sort()
    .map(name => `tests/e2e/${name}`);
}

function listE2eFiles(rootDir) {
  const e2eDir = path.join(rootDir, "tests", "e2e");
  const result = [];
  const walk = dir => {
    for (const entry of fs.readdirSync(dir, {withFileTypes: true})) {
      const full = path.join(dir, entry.name);
      if (entry.isDirectory()) walk(full);
      else result.push(toPosix(path.relative(rootDir, full)));
    }
  };
  walk(e2eDir);
  return result;
}

// Maps every helper file to the test files that require it directly or through
// other helpers (static relative require() calls only).
function buildDependents(rootDir, allFiles) {
  const fileSet = new Set(allFiles);
  const deps = new Map();
  for (const file of allFiles) {
    if (!file.endsWith(".cjs")) continue;
    const text = fs.readFileSync(path.join(rootDir, file), "utf8");
    const required = new Set();
    for (const match of text.matchAll(STATIC_REQUIRE)) {
      const spec = match[1];
      if (!spec.startsWith(".")) continue;
      let resolved = path.posix.normalize(path.posix.join(path.posix.dirname(file), spec));
      if (!resolved.endsWith(".cjs")) resolved += ".cjs";
      if (fileSet.has(resolved)) required.add(resolved);
    }
    deps.set(file, required);
  }
  const dependents = new Map();
  const add = (file, testFile) => {
    if (!dependents.has(file)) dependents.set(file, new Set());
    dependents.get(file).add(testFile);
  };
  for (const file of allFiles) {
    if (!file.endsWith(".test.cjs")) continue;
    const seen = new Set();
    const stack = [...(deps.get(file) || [])];
    while (stack.length) {
      const next = stack.pop();
      if (seen.has(next)) continue;
      seen.add(next);
      add(next, file);
      for (const deeper of deps.get(next) || []) stack.push(deeper);
    }
  }
  return dependents;
}

// The CI selector checks out a shallow single commit, so the merge base of
// base and head may be unavailable. Three-dot needs it; two-dot compares the
// two trees directly, which is exact once base is the merge base.
function diffWithFallback(rootDir, args, base, head, paths) {
  try {
    return git(rootDir, ["diff", ...args, `${base}...${head}`, ...paths]);
  } catch (error) {
    return git(rootDir, ["diff", ...args, `${base}..${head}`, ...paths]);
  }
}

function commitExists(rootDir, sha) {
  try {
    git(rootDir, ["cat-file", "-e", `${sha}^{commit}`]);
    return true;
  } catch (error) {
    return false;
  }
}

// Pull request events check out GitHub's synthetic merge commit for the PR:
// its second parent is the pull request head and its first parent is the base
// branch tip the merge started from. The event's base.sha stays where the base
// branch was when the event fired, so diffing against it absorbs every base
// commit merged since then. Diffing against the merge's first parent keeps the
// selection to the pull request's own changes; the shallow checkout does not
// include that parent, so it is fetched on demand.
function resolveDiffBase(rootDir, base, head, prHeadSha) {
  if (!prHeadSha) return base;
  let parents;
  try {
    parents = git(rootDir, ["cat-file", "-p", head]).split(/\r?\n/)
      .filter(line => line.startsWith("parent "))
      .map(line => line.slice("parent ".length).trim());
  } catch (error) {
    return base;
  }
  if (parents.length < 2 || parents[1].toLowerCase() !== prHeadSha.toLowerCase()) return base;
  const mergeParent = parents[0];
  if (mergeParent.toLowerCase() === base.toLowerCase()) return base;
  if (!commitExists(rootDir, mergeParent)) {
    try {
      git(rootDir, ["fetch", "--no-tags", "--depth=1", "origin", mergeParent]);
    } catch (error) {
      return base;
    }
  }
  return commitExists(rootDir, mergeParent) ? mergeParent : base;
}

function changedPaths(rootDir, base, head) {
  return diffWithFallback(rootDir, ["--name-only", "--no-renames"], base, head, [])
    .split(/\r?\n/)
    .map(line => line.trim())
    .filter(Boolean)
    .map(toPosix);
}

function ledgerCardIds(rootDir, base, head) {
  const diff = diffWithFallback(rootDir, ["--unified=0"], base, head, ["--", LEDGER_PATH]);
  const ids = new Set();
  for (const line of diff.split(/\r?\n/)) {
    const match = /^[+-]([A-Ea-e]\d{3}),/.exec(line);
    if (match) ids.add(match[1].toUpperCase());
  }
  return ids;
}

function isDocumentation(file) {
  return file.startsWith("docs/") || file.endsWith(".md");
}

// Paths that cannot change the web server binary or the browser scenarios a
// test exercises, so they must not widen an otherwise narrow selection.
function isE2eIrrelevant(file) {
  if (file.startsWith(".github/") && file !== ".github/workflows/web-e2e.yml") return true;
  if (file.startsWith("data/bga-card-tests/")) return true;
  if (file === "scripts/e2e-durations.json") return true;
  if (file.startsWith("tests/") && !file.startsWith("tests/e2e/")) return true;
  return isRustTestOnly(file);
}

// Rust test-only sources follow the repo convention of `*_tests.rs`, `tests.rs`
// or a `tests/` subdirectory and are compiled under `#[cfg(test)]` only.
function isRustTestOnly(file) {
  if (!file.startsWith("src/")) return false;
  const parts = file.split("/");
  const base = parts[parts.length - 1];
  return base.endsWith("_tests.rs") || base === "tests.rs" || parts.slice(0, -1).includes("tests");
}

function decide({rootDir, base, head, full, changedFile, ledgerCards, prHeadSha}) {
  const tests = listTests(rootDir);
  if (full !== null) {
    return {mode: "full", files: [], reasons: [`full suite requested: ${full}`]};
  }
  const diffBase = base && head ? resolveDiffBase(rootDir, base, head, prHeadSha) : base;
  const changed = changedFile
    ? fs.readFileSync(changedFile, "utf8").split(/\r?\n/).map(line => line.trim()).filter(Boolean).map(toPosix)
    : changedPaths(rootDir, diffBase, head);
  const allFiles = listE2eFiles(rootDir);
  const dependents = buildDependents(rootDir, allFiles);
  const testSet = new Set(tests);
  const selected = new Set();
  const reasons = [];
  const cardIds = new Set();
  let fullReason = null;

  for (const file of changed) {
    if (testSet.has(file)) {
      selected.add(file);
      reasons.push(`changed e2e test: ${file}`);
      continue;
    }
    const spec = CARD_SPEC.exec(file);
    if (spec) {
      cardIds.add(spec[1].toUpperCase());
      reasons.push(`changed card spec: ${file}`);
      continue;
    }
    if (file === LEDGER_PATH) {
      let ids;
      if (ledgerCards !== null) {
        ids = ledgerCards.split(",").map(id => id.trim().toUpperCase()).filter(Boolean);
      } else if (base && head) {
        ids = [...ledgerCardIds(rootDir, diffBase, head)];
        if (!ids.length) {
          fullReason = `ledger changed but no card rows were read from the diff: ${LEDGER_PATH}`;
          break;
        }
      } else {
        fullReason = "ledger changed without a card diff";
        break;
      }
      for (const id of ids) cardIds.add(id);
      reasons.push(`changed ledger rows: ${LEDGER_PATH}`);
      continue;
    }
    if (file.startsWith("tests/e2e/")) {
      if (file.endsWith(".cjs") && dependents.has(file)) {
        const users = [...dependents.get(file)].sort();
        for (const test of users) selected.add(test);
        reasons.push(`changed e2e helper: ${file} (${users.length} dependent tests)`);
        continue;
      }
      fullReason = `e2e support file changed without a static require mapping: ${file}`;
      break;
    }
    if (isDocumentation(file)) continue;
    if (isE2eIrrelevant(file)) continue;
    fullReason = `shared path changed: ${file}`;
    break;
  }

  if (!fullReason) {
    for (const id of [...cardIds].sort()) {
      const token = id.toLowerCase();
      const named = tests.filter(test =>
        path.posix.basename(test).replace(/\.test\.cjs$/, "").split("-").includes(token));
      const mapped = (CARD_TEST_FILES[id] || []).filter(test => testSet.has(test));
      const matches = [...new Set([...named, ...mapped])];
      for (const test of matches) selected.add(test);
      reasons.push(matches.length
        ? `card ${id}: ${matches.length} e2e test(s)`
        : `card ${id}: no e2e test file`);
    }
  }

  if (fullReason) {
    return {mode: "full", files: [], reasons: [...reasons, fullReason]};
  }
  const files = [...selected].sort();
  if (!files.length) {
    return {mode: "none", files: [], reasons: reasons.length ? reasons : ["no selected tests"]};
  }
  return {mode: "selected", files, reasons};
}

function writeOutputs(outputs, target) {
  if (!target) return;
  const lines = [];
  for (const [key, value] of Object.entries(outputs)) {
    const text = String(value);
    if (text.includes("\n")) {
      lines.push(`${key}<<__E2E_OUTPUT_END__`, text, "__E2E_OUTPUT_END__");
    } else {
      lines.push(`${key}=${text}`);
    }
  }
  fs.appendFileSync(target, `${lines.join("\n")}\n`);
}

function main() {
  let args = {
    rootDir: defaultRoot,
    base: null,
    head: null,
    full: null,
    changedFile: null,
    ledgerCards: null,
    prHeadSha: null,
    output: process.env.GITHUB_OUTPUT || null,
  };
  let decision;
  try {
    args = parseArgs(process.argv.slice(2));
    decision = decide(args);
  } catch (error) {
    decision = {
      mode: "full",
      files: [],
      reasons: [`selector fell back to the full suite: ${error.message}`],
    };
  }
  const shards = decision.mode === "full" ? FULL_SHARDS : SELECTED_SHARDS;
  const summary = decision.reasons.join("; ");
  process.stdout.write(
    `e2e selection mode=${decision.mode} tests=${decision.files.length} `
    + `shards=${shards.length}\nreason: ${summary}\n`,
  );
  for (const file of decision.files) process.stdout.write(`  ${file}\n`);
  writeOutputs({
    mode: decision.mode,
    files: decision.files.join("\n"),
    shards: JSON.stringify(shards),
    shard_total: shards.length,
    selected_count: decision.files.length,
    reason: summary.slice(0, 1000),
  }, args.output);
}

if (require.main === module) main();

module.exports = {decide};
