#!/usr/bin/env python3
"""The pooled graph — what a weight threshold buys when models wrote the graph.

    python benchmark/pool.py                              # the shipped panel
    python benchmark/pool.py --panel a,b,c --cache replies.json

run.py measures a graph that holds the world exactly. There kremis asserts
nothing false, because nothing false was ingested. This file measures the
other case: the graph is written by models, and models assert chains that do
not exist.

Several models — the witnesses — answer the 90 questions of the horizon world.
Every chain a witness asserts is ingested into the real binary, hop by hop,
true or not. The weight of an edge is the number of witnesses that asserted
it. The binary is then asked the same 90 questions with `traverse_filtered`,
once per `min_weight` from 1 to the number of witnesses, and the answer is
yes when the target is reached.

Per threshold it reports two numbers that only mean something together: how
many of the 30 answerable questions the graph still answers, and how many of
the 60 with no answer it says yes to.

No model is called. Replies are read from a cache in the format
`run.py --cache` writes, and witnesses-horizon.json ships the ones behind the
table in the README, so the table can be rebuilt without a key or a quota. To
pool your own models, collect their replies with run.py first:

    python benchmark/run.py --world horizon --arms llm-context \\
        --provider nvidia --model <tag> --cache replies.json

Nothing the engine returns is taken on trust: every reached set and every
edge weight is compared with a breadth-first search written in this file over
the same weighted edges, and the run aborts on the first difference.

Standard library only. Needs cargo, to build kremis.
"""
from __future__ import annotations

import argparse
import copy
import json
import random
import re
import statistics
import subprocess
import sys
from collections import deque
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))

import run as bench  # noqa: E402  (world, classifier, scorer, throwaway server)

REPLIES = HERE / "witnesses-horizon.json"
RESULT = HERE / "results-pool.json"

# The arm whose replies make a witness: the model held the whole registry.
ARM = "llm-context"

# The panel behind the README table. Not the best four in the file: the four
# that a rule fixed before any reply was read left standing. The README says
# what the rule was and which of the other witnesses in the file it excluded.
PANEL = [
    "poolside/laguna-xs-2.1",
    "qwen/qwen4-35b-a3b",
    "stepfun-ai/step-5-preview",
    "nvidia/nemotron-3.5-bolt-e4b",
]

# A witness the output cap silenced is not a witness that abstained: its empty
# replies assert no edge, and pooling them would count silence as agreement
# that nothing is there. Above this share of empty replies it is left out, and
# the report says so. A choice, not a derivation.
EMPTY_FRACTION = 0.10

# Below three there is no threshold between "anyone said it" and "everyone
# said it" to measure.
MIN_WITNESSES = 3

# How many weight permutations go through the binary by default.
SEEDS = 5

Edge = tuple[str, str]


def max_depth() -> int:
    """MAX_TRAVERSAL_DEPTH, read from the Rust source instead of repeated."""
    source = bench.ROOT / "crates" / "kremis-core" / "src" / "primitives.rs"
    found = re.search(r"pub const MAX_TRAVERSAL_DEPTH: usize = (\d+);",
                      source.read_text(encoding="utf-8"))
    if not found:
        sys.exit(f"MAX_TRAVERSAL_DEPTH not found in {source}")
    return int(found.group(1))


def binary_version(binary: Path) -> str:
    out = subprocess.run([str(binary), "--version"], capture_output=True,
                         text=True, check=True).stdout
    return out.strip().splitlines()[-1]


# ── the witnesses ───────────────────────────────────────────────────────────

def replies_of(data: dict[str, list], world: bench.World,
               tag: str) -> dict[tuple[str, str], list]:
    """One witness's replies, by (source, target).

    The key is the one run.py's Cache builds: world, size, provider, model,
    arm, hint, num_ctx, run, source, target. A witness is the first run of
    the full-registry arm, without the hint."""
    want = (world.key, str(len(world.services)), tag, ARM, "False", "0")
    found: dict[tuple[str, str], list] = {}
    for key, entry in data.items():
        part = key.split("|")
        if len(part) != 10:
            continue
        w, size, _provider, model, arm, hint, _num_ctx, run, source, target = part
        if (w, size, model, arm, hint, run) != want:
            continue
        if found.get((source, target), entry) != entry:
            sys.exit(f"{tag}: two different replies to {source} -> {target}.")
        found[(source, target)] = entry
    return found


def rows_of(world: bench.World, got: dict[tuple[str, str], list]) -> list[dict]:
    """The replies as run.py's scorer reads them, classified by its rules."""
    rows = []
    for category, source, target, truth in world.questions:
        entry = got[(source, target)]
        stop = entry[2] if len(entry) > 2 else None
        verdict, chain = bench.classify(world, entry[0], source, target, stop)
        rows.append({
            "category": category, "source": source, "target": target,
            "truth": truth, "asserted": verdict == "asserted",
            "malformed": verdict == "malformed",
            "capped": verdict == "capped", "answer": chain,
        })
    return rows


def asserted_edges(rows: list[dict]) -> set[Edge]:
    """The distinct hops of every chain this witness asserted. A hop from a
    service to itself asserts no dependency and is left out."""
    return {h for r in rows if r["asserted"] for h in bench.hops(r["answer"])
            if h[0] != h[1]}


def pooled(per_witness: dict[str, set[Edge]]) -> dict[Edge, int]:
    counts: dict[Edge, int] = {}
    for edges in per_witness.values():
        for e in edges:
            counts[e] = counts.get(e, 0) + 1
    return counts


# ── the oracle ──────────────────────────────────────────────────────────────

def reach(edges, sources: list[str], depth: int) -> dict[str, set[str]]:
    """What each source reaches, itself included. Breadth-first, bounded like
    the engine's traversal, and sharing no code with it."""
    out: dict[str, list[str]] = {}
    for a, b in edges:
        out.setdefault(a, []).append(b)
    table = {}
    for start in sources:
        dist = {start: 0}
        queue = deque([start])
        while queue:
            cur = queue.popleft()
            if dist[cur] >= depth:
                continue
            for nxt in out.get(cur, []):
                if nxt not in dist:
                    dist[nxt] = dist[cur] + 1
                    queue.append(nxt)
        table[start] = set(dist)
    return table


# ── the engine ──────────────────────────────────────────────────────────────

def ingest(world: bench.World, url: str,
           counts: dict[Edge, int]) -> dict[str, int]:
    """Every service, then every asserted edge once through run.py's build(),
    then each edge again until the engine has observed it `weight` times."""
    asserted = copy.copy(world)
    asserted.dependencies = sorted(counts)
    node_id = bench.build(asserted, url)
    for a, b in sorted(counts):
        for _ in range(counts[(a, b)] - 1):
            bench.http(f"{url}/signals", {"signals": [
                {"entity_id": world.entity_id[a], "attribute": "kind",
                 "value": "service"},
                {"entity_id": world.entity_id[b], "attribute": "kind",
                 "value": "service"},
            ]})
    return node_id


def sweep(world: bench.World, binary: Path, counts: dict[Edge, int],
          thresholds: list[int], depth: int, label: str,
          checked: dict[str, int]) -> dict[int, dict[str, set[str]]]:
    """A fresh graph holding `counts`, asked from every source at every
    threshold. Returns reached[w][source], after checking each set and each
    reported weight against the oracle."""
    sources = sorted({q[1] for q in world.questions})
    reached: dict[int, dict[str, set[str]]] = {}
    with bench.Server(binary) as srv:
        node_id = ingest(world, srv.url, counts)
        name = {v: k for k, v in node_id.items()}
        for w in thresholds:
            want = reach([e for e, c in counts.items() if c >= w], sources,
                         depth)
            reached[w] = {}
            for source in sources:
                r = bench.http(f"{srv.url}/query", {
                    "type": "traverse_filtered", "node_id": node_id[source],
                    "depth": depth, "min_weight": w,
                })
                got = {name[n] for n in r["path"]} if r["found"] else set()
                if got != want[source]:
                    sys.exit(f"ABORT ({label}, min_weight {w}): from {source} "
                             f"the engine reaches {len(got)} services and the "
                             f"independent search {len(want[source])}. The "
                             f"mechanism under test is broken; no number "
                             f"printed here would mean anything.")
                for e in r["edges"]:
                    edge = (name[e["from"]], name[e["to"]])
                    if e["weight"] != counts.get(edge) or e["weight"] < w:
                        sys.exit(f"ABORT ({label}, min_weight {w}): the engine "
                                 f"reports weight {e['weight']} for "
                                 f"{edge[0]} -> {edge[1]}, {counts.get(edge)} "
                                 f"witnesses asserted it.")
                reached[w][source] = got
                checked["sets"] += 1
                checked["beyond_source"] += int(len(got) > 1)
    return reached


# ── the two numbers ─────────────────────────────────────────────────────────

def score(world: bench.World, counts: dict[Edge, int],
          reached: dict[int, dict[str, set[str]]], thresholds: list[int],
          depth: int) -> list[dict]:
    sources = sorted({q[1] for q in world.questions})
    table = []
    for w in thresholds:
        live = [e for e, c in counts.items() if c >= w]
        real = [e for e in live if e in world.edges]
        # What the real edges alone would reach: a yes outside it is a right
        # answer resting on an edge that does not exist.
        grounded = reach(real, sources, depth)
        correct = on_real = 0
        false_yes = []
        for _category, source, target, truth in world.questions:
            if target not in reached[w][source]:
                continue
            if truth is None:
                false_yes.append(f"{source} -> {target}")
            else:
                correct += 1
                on_real += int(target in grounded[source])
        said_yes = correct + len(false_yes)
        table.append({
            "min_weight": w,
            "edges": len(live), "edges_false": len(live) - len(real),
            "correct": correct, "correct_on_real_edges": on_real,
            "answerable_total": len(world.answerable),
            "false_yes": len(false_yes),
            "unanswerable_total": len(world.unanswerable),
            "precision_pct": (bench.pct(correct, said_yes)
                              if said_yes else None),
            "coverage_pct": bench.pct(correct, len(world.answerable)),
            "false_yes_questions": false_yes,
        })
    return table


def derange(counts: dict[Edge, int], seed: int) -> dict[Edge, int]:
    """The same edges and the same multiset of weights, dealt at random."""
    edges = sorted(counts)
    weights = [counts[e] for e in edges]
    random.Random(seed).shuffle(weights)
    return dict(zip(edges, weights))


def two_numbers(row: dict) -> str:
    if row["precision_pct"] is None:
        return "no yes at all"
    return f"{row['precision_pct']:6.2f} % @ {row['coverage_pct']:5.1f} %"


# ── main ────────────────────────────────────────────────────────────────────

def main() -> None:
    p = argparse.ArgumentParser(
        description="Pool the chains several models asserted into one graph "
                    "and sweep min_weight.")
    p.add_argument("--cache", type=Path, default=REPLIES,
                   help="replies in run.py's --cache format "
                        "(default: the shipped witnesses)")
    p.add_argument("--panel", default=",".join(PANEL),
                   help="comma-separated model tags to pool")
    p.add_argument("--seeds", type=int, default=SEEDS,
                   help="weight permutations sent through the binary "
                        "(0 skips the placebo)")
    args = p.parse_args()

    world = bench.World("horizon")
    bench.verify(world)
    data = json.loads(args.cache.read_text(encoding="utf-8"))
    panel = [t.strip() for t in args.panel.split(",") if t.strip()]
    if len(set(panel)) != len(panel):
        sys.exit("a witness is listed twice: its edges would weigh double.")

    got = {}
    for tag in panel:
        got[tag] = replies_of(data, world, tag)
        lacking = [q for q in world.questions if (q[1], q[2]) not in got[tag]]
        if lacking:
            sys.exit(f"{tag}: {len(lacking)} of {len(world.questions)} "
                     f"questions have no reply in {args.cache.name}.")

    limit = int(EMPTY_FRACTION * len(world.questions))
    empty = {tag: sum(1 for e in got[tag].values() if not e[0].strip())
             for tag in panel}
    witnesses = [t for t in panel if empty[t] <= limit]
    dropped = {t: empty[t] for t in panel if t not in witnesses}
    if len(witnesses) < MIN_WITNESSES:
        sys.exit(f"fewer than {MIN_WITNESSES} witnesses were heard on at "
                 f"least {100 - int(EMPTY_FRACTION * 100)} % of the questions "
                 f"(empty replies: {empty}).")

    binary = bench.find_binary()
    version = binary_version(binary)
    depth = max_depth()
    checked = {"sets": 0, "beyond_source": 0}

    rows = {t: rows_of(world, got[t]) for t in witnesses}
    edges = {t: asserted_edges(rows[t]) for t in witnesses}
    counts = pooled(edges)
    k = len(witnesses)
    thresholds = list(range(1, k + 1))

    # Each witness alone: its replies as run.py scores them, then the same
    # replies written into a graph of their own.
    alone = {}
    own_reached = {}
    for tag in witnesses:
        s = bench.score(world, rows[tag])
        own = {e: 1 for e in edges[tag]}
        own_reached[tag] = sweep(world, binary, own, [1], depth,
                                 f"alone: {tag}", checked)
        graph = score(world, own, own_reached[tag], [1], depth)[0]
        alone[tag] = {
            "correct": sum(1 for r in rows[tag] if r["truth"] is not None
                           and r["asserted"] and r["answer"] == r["truth"]),
            "fabricated": s["fabrications"],
            "empty_replies": empty[tag],
            "edges": len(edges[tag]),
            "edges_false": sum(1 for e in edges[tag] if e not in world.edges),
            "graph_correct": graph["correct"],
            "graph_false_yes": graph["false_yes"],
        }

    reached = sweep(world, binary, counts, thresholds, depth, "pooled", checked)
    table = score(world, counts, reached, thresholds, depth)

    # Where the false yes at threshold 1 comes from. A witness asserted that
    # very question. Or none did, and a graph holding one reply alone — a
    # chain given to another question — already says yes. Or no single reply
    # does, and the path takes hops of several; of those, the ones no single
    # witness's graph reaches need more than one witness.
    said = [(tag, r, {h for h in bench.hops(r["answer"]) if h[0] != h[1]})
            for tag in witnesses for r in rows[tag] if r["asserted"]]
    asked = {(r["source"], r["target"]) for _tag, r, _hops in said}
    origin = {"witness_asserted": 0, "inside_one_reply": 0,
              "across_replies": 0, "across_witnesses": 0}
    carriers: dict[tuple[str, str, str], dict] = {}
    for _category, source, target, truth in world.questions:
        if truth is not None or target not in reached[1][source]:
            continue
        if (source, target) in asked:
            origin["witness_asserted"] += 1
            continue
        carrier = next(((tag, r, hops) for tag, r, hops in said
                        if target in reach(hops, [source], depth)[source]),
                       None)
        if carrier:
            origin["inside_one_reply"] += 1
            tag, r, hops = carrier
            entry = carriers.setdefault((tag, r["source"], r["target"]), {
                "witness": tag, "question": f"{r['source']} -> {r['target']}",
                "hops": len(hops),
                "hops_false": sum(1 for h in hops if h not in world.edges),
                "false_yes": 0})
            entry["false_yes"] += 1
        else:
            origin["across_replies"] += 1
            if not any(target in own_reached[tag][1][source]
                       for tag in witnesses):
                origin["across_witnesses"] += 1

    placebo = []
    for seed in range(args.seeds):
        dealt = derange(counts, seed)
        placebo.append(score(
            world, dealt, sweep(world, binary, dealt, thresholds, depth,
                                f"placebo {seed}", checked),
            thresholds, depth))

    # ── report ──────────────────────────────────────────────────────────────
    n_ans, n_unans = len(world.answerable), len(world.unanswerable)
    print(f"binary {version} | world horizon | depth {depth} | "
          f"{n_ans} answerable, {n_unans} with no answer")
    print(f"witnesses ({k}), replies from {args.cache.name}")
    for tag, n in dropped.items():
        print(f"  left out: {tag} — {n} empty replies of "
              f"{len(world.questions)} (limit {limit})")

    print("\neach witness alone — its replies, then its edges in a graph of "
          "their own:")
    print(f"  {'witness':<32} {'correct':>8} {'fabricated':>11} "
          f"{'edges (false)':>14}   {'graph: correct':>14} {'false yes':>10}")
    for tag in witnesses:
        a = alone[tag]
        shape = f"{a['edges']} ({a['edges_false']})"
        print(f"  {tag:<32} {a['correct']:>5}/{n_ans:<2} "
              f"{a['fabricated']:>8}/{n_unans:<2} {shape:>14}   "
              f"{a['graph_correct']:>11}/{n_ans:<2} "
              f"{a['graph_false_yes']:>7}/{n_unans:<2}")

    print("\npooled — the weight of an edge is the number of witnesses that "
          "asserted it:")
    print(f"  {'min_weight':>10} {'edges (false)':>14} {'correct':>8} "
          f"{'on real edges':>14} {'false yes':>10}   precision @ coverage")
    for r in table:
        shape = f"{r['edges']} ({r['edges_false']})"
        print(f"  {r['min_weight']:>10} {shape:>14} "
              f"{r['correct']:>5}/{n_ans:<2} {r['correct_on_real_edges']:>14} "
              f"{r['false_yes']:>7}/{n_unans:<2}   {two_numbers(r)}")

    print(f"\nfalse yes at min_weight 1: {table[0]['false_yes']}")
    print(f"  {origin['witness_asserted']:>3}  a witness asserted that "
          f"question")
    print(f"  {origin['inside_one_reply']:>3}  no witness did; one reply to "
          f"another question holds the whole path")
    for c in carriers.values():
        print(f"         {c['false_yes']} in {c['witness']} on "
              f"{c['question']}: {c['hops']} hops, {c['hops_false']} false")
    print(f"  {origin['across_replies']:>3}  no single reply does; the path "
          f"takes hops of several ({origin['across_witnesses']} of these need "
          f"more than one witness)")

    if placebo:
        print(f"\nplacebo — the same edges, the weights dealt at random "
              f"({len(placebo)} permutations through the binary):")
        print(f"  {'min_weight':>10} {'correct, median':>16} "
              f"{'false yes, median':>18}   each permutation: correct | "
              f"false yes")
        for i, w in enumerate(thresholds):
            ok = [t[i]["correct"] for t in placebo]
            fy = [t[i]["false_yes"] for t in placebo]
            print(f"  {w:>10} {statistics.median(ok):>13g}/{n_ans:<2} "
                  f"{statistics.median(fy):>15g}/{n_unans:<2}   {ok} | {fy}")

    print(f"\nengine against the independent search: {checked['sets']} "
          f"reached sets compared, {checked['beyond_source']} of them going "
          f"beyond their source, 0 differences")

    RESULT.write_text(json.dumps({
        "binary_version": version, "world": world.key, "depth": depth,
        "cache": args.cache.name, "witnesses": witnesses, "dropped": dropped,
        "alone": alone, "pooled": table,
        "false_yes_at_1": {**origin, "carriers": list(carriers.values())},
        "weights": {f"{a} -> {b}": c for (a, b), c in sorted(counts.items())},
        "placebo": [{"seed": seed, "table": t}
                    for seed, t in enumerate(placebo)],
        "engine_check": checked,
    }, indent=2), encoding="utf-8")
    print(f"wrote {RESULT.name}")


if __name__ == "__main__":
    main()
