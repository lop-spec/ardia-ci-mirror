#!/usr/bin/env node
import { existsSync, readdirSync, readFileSync, statSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { pairedBootstrap } from "./desktop/vitals/stats.mjs";

const HERE = fileURLToPath(import.meta.url);

function usage() {
  return "usage: node scripts/benchmarks/windows-paired.mjs --pairs <dir> [--noise <dir>] [--out <file>] [--json]";
}

export function parseArgs(argv) {
  const args = { pairs: null, noise: null, out: null, json: false };
  for (let i = 0; i < argv.length; i += 1) {
    const arg = argv[i];
    if (arg === "--pairs") args.pairs = argv[++i] ?? null;
    else if (arg === "--noise") args.noise = argv[++i] ?? null;
    else if (arg === "--out") args.out = argv[++i] ?? null;
    else if (arg === "--json") args.json = true;
    else if (arg === "--help" || arg === "-h") return { help: true };
    else throw new Error(`unknown argument '${arg}'\n${usage()}`);
  }
  if (!args.pairs) throw new Error(`--pairs is required\n${usage()}`);
  return args;
}

function sampleFiles(root) {
  const out = [];
  const visit = (dir) => {
    for (const name of readdirSync(dir)) {
      const path = join(dir, name);
      if (statSync(path).isDirectory()) visit(path);
      else if (name === "samples.jsonl") out.push(path);
    }
  };
  visit(root);
  return out.sort();
}

export function readSamples(root) {
  const absolute = resolve(root);
  if (!existsSync(absolute)) throw new Error(`no such directory: ${absolute}`);
  const files = sampleFiles(absolute);
  const rows = [];
  for (const file of files) {
    const lines = readFileSync(file, "utf8").split(/\r?\n/);
    for (let line = 1; line <= lines.length; line += 1) {
      const text = lines[line - 1].trim();
      if (!text) continue;
      let row;
      try {
        row = JSON.parse(text);
      } catch {
        throw new Error(`${file}:${line}: not JSON: ${text.slice(0, 120)}`);
      }
      rows.push({ ...row, file });
    }
  }
  return rows;
}

export function groupPairs(rows) {
  const groups = new Map();
  for (const row of rows) {
    if (row.case == null || row.metric == null || row.pair == null || row.arm == null) {
      throw new Error(`sample row needs case, metric, pair and arm: ${row.file}`);
    }
    if (!Number.isFinite(row.value)) {
      throw new Error(`sample row has a non-numeric value for ${row.case}/${row.metric} pair ${row.pair}`);
    }
    if (row.arm !== "control" && row.arm !== "candidate") {
      throw new Error(`sample arm must be control or candidate, got '${row.arm}'`);
    }
    const key = `${row.case}\u0000${row.metric}\u0000${row.unit ?? ""}\u0000${row.better ?? "lower"}`;
    if (!groups.has(key)) {
      groups.set(key, {
        case: row.case,
        metric: row.metric,
        unit: row.unit ?? "",
        better: row.better ?? "lower",
        pairs: new Map(),
      });
    }
    const group = groups.get(key);
    const pair = group.pairs.get(row.pair) ?? {};
    if (pair[row.arm] != null) {
      throw new Error(`duplicate ${row.arm} sample for ${row.case}/${row.metric} pair ${row.pair}`);
    }
    pair[row.arm] = row.value;
    group.pairs.set(row.pair, pair);
  }
  return [...groups.values()].sort((a, b) =>
    `${a.case}\u0000${a.metric}`.localeCompare(`${b.case}\u0000${b.metric}`),
  );
}

export function analyzeGroup(group) {
  const pairIds = [...group.pairs.keys()].sort((a, b) => a - b);
  const control = [];
  const candidate = [];
  const incomplete = [];
  for (const id of pairIds) {
    const pair = group.pairs.get(id);
    if (pair.control == null || pair.candidate == null) {
      incomplete.push(id);
      continue;
    }
    control.push(pair.control);
    candidate.push(pair.candidate);
  }
  const comparison = pairedBootstrap(control, candidate, {
    lowerIsBetter: group.better !== "higher",
  });
  return {
    case: group.case,
    metric: group.metric,
    unit: group.unit,
    better: group.better,
    pairs: pairIds.length,
    complete: control.length,
    incomplete,
    medianControl: median(control),
    medianCandidate: median(candidate),
    ...(comparison
      ? {
          delta: comparison.delta,
          percent: comparison.percent,
          ci95: comparison.ci95,
          outcome: comparison.outcome,
          verdict: comparison.verdict,
          flags: comparison.flags,
        }
      : { outcome: "NO_DATA", flags: ["no complete pairs"] }),
  };
}

function median(values) {
  if (!values.length) return null;
  const sorted = [...values].sort((a, b) => a - b);
  const middle = Math.floor(sorted.length / 2);
  return sorted.length % 2 ? sorted[middle] : (sorted[middle - 1] + sorted[middle]) / 2;
}

export function analyze(rows, noiseRows = []) {
  const groups = groupPairs(rows).map(analyzeGroup);
  const noise = noiseRows.length
    ? groupPairs(noiseRows).map((group) => {
        const compared = analyzeGroup(group);
        return {
          case: compared.case,
          metric: compared.metric,
          unit: compared.unit,
          pairs: compared.pairs,
          complete: compared.complete,
          percent: compared.percent ?? null,
          ci95: compared.ci95 ?? null,
        };
      })
    : [];
  const noiseByKey = new Map(noise.map((n) => [`${n.case}\u0000${n.metric}`, n]));
  for (const group of groups) {
    const reference = noiseByKey.get(`${group.case}\u0000${group.metric}`);
    if (!reference || reference.percent == null || group.percent == null) continue;
    group.noisePercent = reference.percent;
    group.aboveNoise =
      Math.sign(group.percent) === Math.sign(reference.percent) &&
      Math.abs(group.percent) > Math.abs(reference.percent);
    if (group.outcome === "WIN" && !group.aboveNoise) {
      group.flags = [...(group.flags ?? []), "within A/A noise"];
      group.outcome = "NOISE";
    }
  }
  const incomplete = groups.filter((g) => g.incomplete.length || g.complete === 0);
  return {
    tool: "windows-paired",
    pairs: groups,
    noise,
    incomplete: incomplete.map((g) => ({ case: g.case, metric: g.metric, missing: g.incomplete })),
    ok: incomplete.length === 0,
  };
}

export function formatReport(result) {
  const lines = ["# Windows paired comparison", ""];
  for (const group of result.pairs) {
    const fmt = (value) =>
      value == null ? "n/a" : `${Number(value.toFixed(3))}`;
    const ci = group.ci95 ? ` CI95 [${group.ci95.map((x) => Number(x.toFixed(3))).join(", ")}]` : "";
    const noise = group.noisePercent == null ? "" : ` (A/A noise ${Number(group.noisePercent.toFixed(2))}%)`;
    lines.push(
      `- ${group.case}/${group.metric} (${group.unit || "value"}, ${group.better} is better): ` +
        `A ${fmt(group.medianControl)} vs B ${fmt(group.medianCandidate)}, ` +
        `delta ${fmt(group.delta)} (${group.percent == null ? "n/a" : Number(group.percent.toFixed(2))}%)` +
        `${ci} · ${group.outcome} · ${group.complete}/${group.pairs} pairs${noise}`,
    );
  }
  if (!result.pairs.length) lines.push("- no samples");
  for (const missing of result.incomplete) {
    lines.push(`- INCOMPLETE ${missing.case}/${missing.metric}: pairs ${missing.missing.join(", ")}`);
  }
  return lines.join("\n");
}

function main(argv) {
  const args = parseArgs(argv);
  if (args.help) {
    process.stdout.write(`${usage()}\n`);
    return;
  }
  const rows = readSamples(args.pairs);
  const noiseRows = args.noise ? readSamples(args.noise) : [];
  const result = analyze(rows, noiseRows);
  const target = args.out ?? join(resolve(args.pairs), "paired-verdict.json");
  writeFileSync(target, `${JSON.stringify(result, null, 2)}\n`);
  process.stdout.write(args.json ? `${JSON.stringify(result, null, 2)}\n` : `${formatReport(result)}\n`);
  if (!result.ok) process.exitCode = 1;
}

if (process.argv[1] && resolve(process.argv[1]) === resolve(HERE)) {
  try {
    main(process.argv.slice(2));
  } catch (error) {
    process.stderr.write(`${error.message}\n`);
    process.exitCode = 1;
  }
}
