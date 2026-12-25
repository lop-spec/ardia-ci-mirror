import { test } from "node:test";
import assert from "node:assert/strict";
import { mkdtempSync, mkdirSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { analyze, formatReport, parseArgs, readSamples } from "./windows-paired.mjs";

const row = (pair, arm, value, extra = {}) =>
  JSON.stringify({ case: "launch", metric: "firstContentMs", unit: "ms", pair, arm, value, ...extra });

test("a consistent improvement is reported as a win over the full pair count", () => {
  const rows = [1, 2, 3, 4, 5].flatMap((pair) => [
    JSON.parse(row(pair, "control", 100 + pair)),
    JSON.parse(row(pair, "candidate", 80 + pair)),
  ]);
  const result = analyze(rows);
  assert.equal(result.ok, true);
  assert.equal(result.pairs.length, 1);
  assert.equal(result.pairs[0].complete, 5);
  assert.equal(result.pairs[0].outcome, "WIN");
  assert.ok(result.pairs[0].percent < -15);
  assert.match(formatReport(result), /WIN · 5\/5 pairs/);
});

test("incomplete pairs are refused instead of being silently averaged", () => {
  const rows = [
    JSON.parse(row(1, "control", 100)),
    JSON.parse(row(1, "candidate", 90)),
    JSON.parse(row(2, "control", 101)),
  ];
  const result = analyze(rows);
  assert.equal(result.ok, false);
  assert.deepEqual(result.incomplete, [{ case: "launch", metric: "firstContentMs", missing: [2] }]);
  assert.equal(result.pairs[0].complete, 1);
});

test("duplicate arms for one pair are rejected", () => {
  const rows = [row(1, "control", 100), row(1, "control", 101), row(1, "candidate", 90)].map((x) =>
    JSON.parse(x),
  );
  assert.throws(() => analyze(rows), /duplicate control sample/);
});

test("a noise run above the effect turns a win into noise", () => {
  const pairs = [1, 2, 3, 4, 5].flatMap((pair) => [
    JSON.parse(row(pair, "control", 100)),
    JSON.parse(row(pair, "candidate", 99)),
  ]);
  const noise = [1, 2, 3, 4, 5].flatMap((pair) => [
    JSON.parse(row(pair, "control", 100)),
    JSON.parse(row(pair, "candidate", 98)),
  ]);
  const result = analyze(pairs, noise);
  assert.equal(result.pairs[0].noisePercent, -2);
  assert.equal(result.pairs[0].outcome, "NOISE");
  assert.match(result.pairs[0].flags.join(" "), /within A\/A noise/);
});

test("samples are read recursively from samples.jsonl files", () => {
  const root = mkdtempSync(join(tmpdir(), "windows-paired-"));
  try {
    mkdirSync(join(root, "launch"));
    writeFileSync(join(root, "launch", "samples.jsonl"), `${row(1, "control", 10)}\n${row(1, "candidate", 9)}\n`);
    assert.equal(readSamples(root).length, 2);
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
});

test("arguments require --pairs and keep mode strings intact", () => {
  assert.throws(() => parseArgs([]), /--pairs is required/);
  assert.deepEqual(parseArgs(["--pairs", "run\\ab", "--noise", "run\\aa"]), {
    pairs: "run\\ab",
    noise: "run\\aa",
    out: null,
    json: false,
  });
});
