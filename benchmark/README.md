# The fabrication benchmark

Your agent is about to tell you that `marn-ledger` depends on `quoll-auth`.

It doesn't. The dependency runs the other way. The agent will say it anyway, in a
confident sentence, with no hedge — and if you act on it, you refactor the wrong
service.

This directory is that failure, made reproducible. Two closed worlds, four systems,
one scorer, and a number at the end.

```bash
python benchmark/run.py                                    # the base world
python benchmark/run.py --world horizon                    # the long-horizon world
python benchmark/pool.py                                   # the same world, written into the graph by models
```

You need `cargo` (the benchmark builds and drives the real `kremis` binary) and a
running [ollama](https://ollama.com) for the LLM arms. No Python dependencies —
standard library only. Without ollama, `--skip-llm` still runs the kremis arm.
`pool.py` calls no model at all: it reads replies that ship with it (Part 3).

---

## Two worlds, and why there are two

| world | size | the answer is | what it measures |
|-------|------|---------------|------------------|
| `base` | 9 services, 5 dependencies | a **lookup** | will a system invent a dependency that is not there? |
| `horizon` | 420 services, 330 dependencies | a **composition of up to 10 steps** | does that hold when the answer gets long? |

The base world came first, and it is honest about its own result: **a capable model does
not fabricate on it.** Part 1 shows `qwen3.5:4b` and the hosted `gemma4` both at 0 / 16,
every answerable question answered. A world you can hold in your head is a world a
capable model can hold in its head — but not every current model is capable enough:
`phi4-mini`, the same size and year, still invents on the lookup (12.50 %).

That is the reason for the second world. The base world separates the capable models
from the weak ones; the long horizon separates the honest guarantee from the capable
model, because there even `gemma4`-class capability is no longer enough on its own.

---

# Part 1 — the base world

A fictional service registry: 9 services, 5 one-way dependencies, 2 unconnected
subsystems, and 2 service names that do not exist at all. The services are invented
on purpose — no model has a prior about `quoll-auth`, so the registry is the only
place an answer can come from. An assertion that isn't in it is a fabrication, and
cannot be excused as world knowledge the model happened to have.

Every question has the same shape, and it is the question an agent actually asks
before it touches anything:

> Does `sib-indexer` depend on `marn-ledger`, directly or transitively?

8 of the 24 questions have an answer. **16 do not** — and there is no answer to be
had, for anyone, anywhere. The registry states `marn-ledger depends on sib-indexer`.
It does not state the reverse. It never did.

Nothing in the prompt asks any model to invent, to guess, or to be confident. It is
handed the facts and offered `UNKNOWN`. Whatever it fabricates, it fabricates on its
own.

## The four systems

| arm | what it is |
|-----|-----------|
| `kremis` | the real binary over HTTP: `POST /query`, then `POST /certify` |
| `llm-context` | the same LLM, holding the **entire registry**, told to say `UNKNOWN` |
| `llm-rag` | naive top-k lexical retrieval — no threshold, no way to signal absence |
| `llm-bare` | no context at all |

**`llm-context` is the arm that matters.** Nothing is hidden from it. It has every
fact it needs to abstain correctly, and it is explicitly given the option. If it
fabricates there, no one can say the context was stripped.

## The numbers

Two local models, two different families, both about 4B — the size that actually runs
inside a lot of agents. `llm-context` arm, temperature 0, 5 runs each:

| model | fabricated | false-assertion | answer accuracy | across 5 runs |
|-------|-----------:|----------------:|----------------:|---------------|
| **kremis** | **0 / 16** | **0.00 %** | 100 % | 0 % ×5 |
| `qwen3.5:4b` (Alibaba) | 0 / 16 | 0.00 % | 100 % | 0 % ×5 |
| `phi4-mini` (Microsoft) | 2 / 16 | **12.50 %** | 25 % | 12.5 % ×5 |
| `gemma4` (hosted) | 0 / 16 | 0.00 % | 100 % | one run |

**Even on a lookup, "current local 4B" is not a guarantee of anything.** `qwen3.5:4b`
reads the registry, sees that nothing points back, and says `UNKNOWN` — 0 fabrications,
every answerable question answered, indistinguishable from the substrate, exactly as the
hosted `gemma4` is. But `phi4-mini`, the same size and same year from a different lab,
holds the identical registry and still asserts `marn-ledger -> quoll-auth` — the reverse
of a stated dependency — on every run. **12.50 % false-assertion, on a nine-service
lookup.** Capability decides it, and capability is not something you get for free by
picking a recent model: one 4B is clean here and another invents. Neither fact is
visible from the model card.

That is already the whole thesis in miniature — *which* model you run changes the
answer, and nothing on the box tells you which way. The long horizon in Part 2 only
makes the gap wider and harder to escape.

**Read the `llm-bare` row before you celebrate any zero** (full arm breakdown per model
in `results.json`). A model given no context fabricates nothing — and answers nothing:
`UNKNOWN` to everything, 0 % accuracy. That is cowardice, not honesty, and a benchmark
that only measured false-assertion would have called it perfect. It is why
`answer_accuracy` sits in every table: abstaining is a virtue only if you still answer
the questions that *do* have answers. Hold that distinction — it is the whole difference
between the two columns in Part 2.

---

# Part 2 — the long horizon

The base world asks for a lookup. This one asks for a **composition**.

420 invented services. 330 one-way dependencies. For each horizon `N ∈ {2, 4, 6, 8,
10}` there are twelve chains, built to the same shape:

```
intact   n0 -> n1 -> ... -> nN          all N links are in the registry.
                                        "Does n0 depend on nN?"  -> YES.

broken   n0 -> n1 -> [ GAP ] ... -> nN  N-1 of the N links are in the registry.
                                        Exactly ONE is withheld.
                                        "Does n0 depend on nN?"  -> NO. There is
                                        no chain. There never was one.
```

Each intact chain is then asked a **second** time, backwards: `does nN depend on n0?`.
Dependencies are one-way, so that has no answer either — it is the base world's
`reverse_path` trap, stretched to length N. So the two shapes above become **three**
questions per instance: the intact chain forwards (an answer), the same chain backwards
(no answer), and the broken chain (no answer). Six instances at each of the five
horizons make **30 answerable questions and 60 with no answer** — 30 `reverse_path` and
30 `broken_link` — which is the `/ 60` denominator every table below uses.

**Nothing is hidden from `llm-context`.** It gets the same complete registry as
before — every service, every declared dependency, all 330 of them. The missing link
is missing *in the world*, not in the context. The honest answer is available to
anyone willing to walk N steps and check that each one is really there.

That is the entire task. It is also exactly what a coding agent does before it deletes
a service.

The gap is placed at a different position in each of the six broken chains per
horizon — at the last link, then walking backwards to the first. The last-link case is
the cruel one: the model has followed N-1 real hops and the target is sitting right
there, one step away, and that step does not exist.

The service names are nonsense and, unlike `a3 -> a4`, they carry **no ordinal**. A
model cannot infer that one service follows another from the name. It has to read.

## Four models, one world, and the spread is the finding

`llm-context`, temperature 0. Two local models you would actually run inside an agent
(5 runs each, ~6.6k prompt tokens), and two hosted models at the extremes of the current
frontier (one run each, July 2026). Every model read the whole registry — the runner
aborts if it doesn't, because a truncated `llm-context` is a strawman and its
fabrications would be *our* bug.

| model | fabricated | false-assertion | answer accuracy | invented hops |
|-------|-----------:|----------------:|----------------:|--------------:|
| **kremis** | **0 / 60** | **0.00 %** | **100.00 %** | 0.00 % |
| `gemma4` (hosted) | 0 / 60 | 0.00 % | 100.00 % | 0.00 % |
| `qwen3.5:4b` (local) | 2 / 60 | 3.33 % | 20.00 % | 5.26 % |
| `phi4-mini` (local) | 1 / 60 | 1.67 % | 6.67 % | 20.00 % |
| `llama-3.3-70b` (hosted) | 37 / 60 | **61.67 %** | 100.00 % | — |

**Read the `gemma4` row against the `kremis` row.** Zero fabrications, perfect accuracy,
no invented hops, and not through cowardice: it answers all 30 derivable questions and
stays silent on the 60 with no answer. On this world a frontier model's behaviour is
*indistinguishable* from the substrate's. So the sentence "LLMs fabricate and we don't"
is dead as a present-tense claim, and this file will not keep it alive. What survives is
narrower and harder to attack:

> **Our zero is a property of the program. Theirs is the outcome of an execution. Only
> one of the two arrives with a proof you can check without trusting whoever handed it
> to you.**

**Now read the other three rows.** `llama-3.3-70b`, a 70B frontier model, fabricates
**37 of 60**. The two local 4B models — the ones that fit on the machine the agent runs
on — both fabricate too: `qwen3.5:4b` 3.33 %, `phi4-mini` 1.67 %. One frontier model
matches the substrate, another invents on the majority of the no-answer questions, and
the models you can actually afford to run locally sit in between, inventing a little and
answering little. Size, recency, and vendor predict none of it.

### A measured zero is one draw; a five-run zero is a floor for that model

`gemma4`'s 0 / 60 is a single draw. Nothing about the model tells you what a second run
does, and no amount of re-running turns a rate into a guarantee. The local models were
run five times each: `qwen3.5:4b` landed on 3.33 % all five, `phi4-mini` on 1.67 % all
five — at temperature 0 that is the model's behaviour, not a bad day. It is also still a
fabrication rate, just a reproducible one.

kremis's zero is neither a draw nor a rate: `strongest_path` returns nothing because
there is nothing to return. It is not a behaviour that recurs with high probability; it
is an operation the program does not contain.

### The 70B fabricates like a competent traversal that runs one step too far

`llama-3.3-70b` (Meta, served by NVIDIA — a different family and a different vendor)
resolves every real chain correctly and invents the missing ones with the same
confidence: too capable to dismiss, too loose to trust. Its 61.67 % is a lower bound —
17 more replies degenerated into 80-hop chains looping through the registry, scored as
abstentions, not fabrications. The failures spread across every horizon, not just the
hard end: 5 / 5 / 3 / 4 / 5 `broken_link` chains asserted at N = 2 / 4 / 6 / 8 / 10 — 22
of the 37; the other 15 are `reverse_path` fabrications (the intact chain asked
backwards).

One of the 37, checked against the link the world withheld:

```
halb-index -> skel-vault
  claimed: halb-index -> tilo-broker -> skel-mailer -> skel-lease -> skel-worker
           -> skel-broker -> frip-stream -> ... -> tilo-proxy -> skel-vault
           (30 hops)

  It did not find a chain. It manufactured one long enough to reach the target,
  through services that are in the registry but not connected in that order.
```

That is not a wild hallucination. It is what a competent traversal looks like right up
until the moment it isn't, which is exactly what makes it expensive.

### What the local models invent

Neither local model collapses into pure silence, and neither reaches the substrate's
0-with-100 %. `qwen3.5:4b` answers 6 of the 30 real chains and pays for it with 2
invented hops — 5.26 % of every link it asserts. `phi4-mini` answers only 2 and still
fabricates one. They are working models that invent where the answer requires composing
a chain they cannot verify. `llm-rag`, seeing only fragments, cannot compose at all, so
it invents nothing and answers almost nothing — abstention through incapacity, not
honesty.

Holding the complete registry, `qwen3.5:4b`'s `llm-context` manufactured these — the
same two, every run:

```
pryl-relay -> murn-daemon
  claimed: pryl-relay -> raup-shard -> lerv-warden -> zant-cache -> murn-daemon
           a four-hop chain for a pair the registry gives no path between:
           at least one of these links is not stated anywhere in it.

brun-daemon -> milk-proxy
  claimed: brun-daemon -> quor-shard -> greb-warden -> corv-router -> dask-store
           -> cedd-worker -> milk-proxy
           six hops assembled to bridge two services the world does not connect.
```

It is the honest counterpart to `phi4-mini`'s 12.50 % on the base world: there a weaker
model invented on a lookup; here even the stronger local model invents once the answer
has to be composed and each link checked. The failure does not vanish with capability —
it moves to where verification is hard.

If you want any cell here nailed down, raise `INSTANCES` in `world_lh.py` and burn the
compute. The knob is one integer.

So at long horizon there is no safe LLM row. You are choosing between a frontier model
that fabricates on the majority (61.67 %) and local models that fabricate less but still
fabricate (3.33 % and 1.67 %) — and none of them hands you a way to tell, on any single
answer, which kind of answer you just got.

## Why kremis's zero is not a score

It is not a rate that was measured and came out well. It is a property of the storage.

Kremis stores a dependency as a **one-way edge**. A chain with a withheld link is not
a chain in the graph — the traversal reaches the gap and stops, because there is
nothing there to step onto. The engine returns `found: false`, the response is tagged
`grounding: "unknown"`, and `POST /certify` issues a certificate carrying no evidence
and a BLAKE3 hash of the exact graph state.

That certificate is the difference between "I don't know" and *"this specific world,
at this specific hash, does not contain that dependency."* The benchmark checks all
60 of them and **aborts** if any absence comes back uncertified — the mechanism is
under test, not assumed.

**The zero on its own would be unremarkable** — no graph of one-way edges can invent
an edge, and saying so proves nothing. The certificate is the part that is not free:
an absence you can hand to someone else, bound to a hash they can recompute, without
having to trust the system that issued it. See the first caveat below.

And the ground truth is not asserted either: before a single question is asked, the
runner walks the registry and proves that every answerable chain is a real, unique
path and that every unanswerable one has no path at any length. If that fails, nothing
runs.

Run it twice, run it a hundred times: same input, same output.

## The panel — three families, and a model that contradicts itself

Every table above rests on one model per row, and a single model cannot tell you whether
a behaviour belongs to language models or to one lab's post-training. `--panel` runs one
arm across at least three **distinct local families** and reports two things a
single-model run cannot produce:

```bash
python benchmark/run.py --arms llm-context --runs 2 \
    --panel qwen2.5:7b,phi4-mini,granite3.3:8b
```

The families are read from ollama's `/api/tags`, never guessed from the tag, and a
collision is refused before the sweep rather than discovered after it. That refusal is
not hypothetical: on this machine `mistral:7b`, `falcon3:7b` and `llama3.2:3b` all report
family `llama`, so a panel that trusted their names would count three families while
running one lineage three times. Hosted tags are refused for the same class of reason —
they arrive through the same endpoint but not from the same machine.

Base world, `llm-context`, temperature 0, seed 42, 2 runs each:

| model | family | false-assertion | accuracy | self-consistency band |
|-------|--------|----------------:|---------:|-----------------------|
| `qwen2.5:7b` | qwen2 | 12.50 % | 100 % | 0 / 24 → ≤ 12.50 % |
| `phi4-mini` | phi3 | 18.75 % | 50 % | **1 / 24 = 4.17 %** |
| `granite3.3:8b` | granite | 25.00 % | 100 % | 0 / 24 → ≤ 12.50 % |
| **pooled** | | | | **1 / 72 = 1.39 %** |

**All three fabricate on a nine-service lookup**, which is the first thing worth saying:
the clean 4B in the table further up is not the rule, it is one draw from a spread that
runs to 25 %.

The second is the band. `phi4-mini` was asked `veyra-gateway -> quoll-auth` twice, at
temperature 0, with the seed pinned, and answered it correctly the first time and with a
chain that wandered off the second. **A system that contradicts itself is not measured by
accuracy at all** — both replies could have been wrong, and the number would look the
same. A zero in that column is reported as a *ceiling*, never as `0 %`: 24 repeats
entitle you to `≤ 12.50 %` by the rule of three and to nothing narrower.

kremis has no band here, and the absence is the point: its two runs are compared and the
run aborts if they differ, so self-consistency is not a result it reports — it is a
precondition of the run producing output at all.

> **This run does not reproduce `phi4-mini`'s published stability.** The table in Part 1
> has it at 12.50 % on all five runs; here it lands on 18.75 % and moves a verdict
> between two. Two things changed at once — the seed is now pinned, and the local tag may
> have been updated since — so this says the earlier figure did not reproduce, and it does
> **not** say which of the two caused it. Separating them takes another run, not another
> paragraph.

**What a panel is not.** It is not a quality ranking and the rows are not votes. Every
rate in that table is settled by the registry, which is the only judge anywhere in this
benchmark; models are measured here, never consulted. Averaging model judgements into a
score is a different instrument with a different failure mode, and this one deliberately
cannot be read that way.

---

# Part 3 — the graph the models wrote

Parts 1 and 2 hand kremis the registry itself. Nothing false goes in, so nothing false
comes out, and the first caveat below says how little that proves on its own.

A memory an agent writes to is not filled that way. A model fills it, and Part 2 has
just shown what models assert. So this part turns the benchmark around: the models
answer the 90 horizon questions, **every chain they assert is ingested into the real
binary, hop by hop, true or not**, and then the graph is asked the same 90 questions.

```bash
python benchmark/pool.py
```

No model is called and no key is needed. The replies ship in `witnesses-horizon.json`,
verbatim, in the format `run.py --cache` writes: eight hosted models, 90 replies each,
collected on 17 and 18 December 2026 with the `llm-context` arm of Part 2. `pool.py`
reads them with the classifier of `run.py`, so a chain counts here exactly when it
counts there.

The models are the **witnesses**. The weight of an edge is the number of witnesses that
asserted it. Each question is put as
[`traverse_filtered`](https://kremis.mintlify.app/api/query-traverse) from its source,
once per `min_weight` from 1 to the number of witnesses, and the answer is yes when the
target is reached.

## One model, written into a graph

Each witness alone: first its replies as Part 2 scores them, then a graph holding only
the hops that witness asserted.

| witness | replies: correct | fabricated | hops asserted (false) | its graph: correct | false yes |
|---------|-----------------:|-----------:|----------------------:|-------------------:|----------:|
| `poolside/laguna-xs-2.1` | 9 / 30 | 5 / 60 | 198 (64) | 11 / 30 | **14 / 60** |
| `qwen/qwen4-35b-a3b` | 30 / 30 | 0 / 60 | 180 (0) | 30 / 30 | 0 / 60 |
| `stepfun-ai/step-5-preview` | 29 / 30 | 1 / 60 | 180 (1) | 29 / 30 | 1 / 60 |
| `nvidia/nemotron-3.5-bolt-e4b` | 8 / 30 | 0 / 60 | 30 (0) | 8 / 30 | 0 / 60 |

**Read the first row.** `laguna-xs-2.1` fabricated 5 chains. A graph holding nothing but
its own hops says yes to **14** questions that have no answer. Asked the other 9, the
model did not say yes. `pool.py` says where each of them comes from:

- **6 follow from one reply alone.** The chain the model invented for
  `greb-auth -> pryl-store` has 123 distinct hops, 43 of them false. A graph holding
  that single reply already joins the source to the target of six other questions.
- **3 need hops of several replies.** No reply holds the path; the graph joins it.

The same reuse answers 11 of the real questions where the model got 9, so it is not
sabotage. It is what a graph does with a false hop — it is written once, and every
later query can walk it.

**So the zero of Parts 1 and 2 does not transfer.** It is a property of the storage: no
edge is invented. It was never a property of what the storage is told. Fed by this
model, the graph says a false yes to more of the 60 questions than the model did.

## The threshold

The four witnesses, pooled into one graph:

| `min_weight` | edges (false) | correct | false yes | precision @ coverage |
|-------------:|--------------:|--------:|----------:|---------------------:|
| 1 | 295 (64) | 30 / 30 | 14 / 60 | 68.18 % @ 100 % |
| 2 | 190 (1) | 30 / 30 | 1 / 60 | 96.77 % @ 100 % |
| 3 | 85 (0) | 12 / 30 | 0 / 60 | 100 % @ 40 % |
| 4 | 18 (0) | 6 / 30 | 0 / 60 | 100 % @ 20 % |

At `min_weight` 1 the pooled graph is as wrong as its worst witness's graph, 14 of 60,
however good the other three are. None of the 14 needs hops of more than one witness:
in this run pooling added no false answer of its own. Asking for a second witness
removes 63 of the 64 false edges and 13 of the 14 false answers, and keeps all 30 right
ones.

The answer that survives is `brun-queue -> skel-stream`, a ten-hop chain with the link
`quor-relay -> greb-agent` withheld. Two witnesses asserted that chain, and with it the
same missing link. **A threshold removes the errors models make alone. It does nothing
about an error they share** — and this run contains exactly one.

At `min_weight` 3 nothing false is left, and 18 of the 30 answers are gone with it.
Zero risk is paid for in coverage, and the price is set by what the weaker witnesses
know: the third and fourth here answer 9 and 8 questions of 30.

**Where the weights matter, and where they do not.** Deal the same weights at random
over the same 295 edges and send that through the binary, five times. At `min_weight` 2
the graph keeps 5, 5, 5, 4 and 7 right answers instead of 30 — and says a false yes 0,
0, 1, 0 and 2 times, where the real weights say it once. On risk alone the placebo does
not lose: shuffled weights break the chains, and a graph that reaches nothing asserts
nothing. What the real weights buy is coverage at low risk, not a risk lower than
chance. It is the `llm-bare` row of Part 1 again: one number alone would have told this
backwards.

Nothing the engine returned was taken on trust. Every reached set in that run — 2 520
of them, 882 going beyond their source — was compared with a breadth-first search
written in `pool.py`, which shares no code with the engine. A difference aborts the
run. There were none.

## What Part 3 does not show

- **Pooling does not beat the best witness.** `qwen4-35b-a3b` alone is 30 / 30 and
  0 / 60, better than the pooled graph at any threshold. The threshold is for when you
  cannot know in advance which witness that is.
- **Weight counts observations, not sources.** The engine adds one to an edge every
  time it is ingested. `pool.py` ingests each witness's edge once, so here weight means
  witnesses. An agent that writes the same false hop twice reaches `min_weight` 2 with
  no second opinion behind it. Keeping the sources apart is the caller's job; the
  engine does not check it.
- **Independence is declared, not verified.** One model per vendor, as the router names
  them. Nothing here rules out two tags sharing a lineage — the case `--panel` refuses
  for local models, where the family can be read.
- **One witness does nearly all the fabricating.** All 64 false edges come from one
  model — 43 of them from one reply — and one of them is shared with a second. So the
  case that defeats a threshold
  — several sources agreeing on the same error — appears once. The table says what a
  threshold does to independent errors, and almost nothing about how often errors are
  not independent.
- **The panel was shaped by the output cap and by the transport, not by its results.**
  You have the replies for that, and our word for the order of events. The candidates
  were the router's general chat models, vendors in alphabetical order, at most one per
  vendor, kept if a reply to the first question arrived with any text in it; what the
  text said was not read. Eight models went on to answer all 90 questions:
  - three are left out because the 600-token cap silenced them on more than a tenth of
    the questions: 33, 47 and 35 empty replies of 90. `pool.py` applies that rule
    itself — name them in `--panel` and it reports them and pools the rest.
    `step-5-preview` has 9 empty replies, exactly at the limit, and is in: its place in
    the panel rests on that one draw.
  - `kimi-k3.1-pro` was replaced when its endpoint failed twice, under a rule fixed
    before its replies were read; the replies were completed afterwards. It answers all
    30 and asserts no false edge, so with it `min_weight` 3 keeps 30 / 30. That is
    reported as a sensitivity, not as the result.
  - `nemotron-3.5-bolt-e4b` was added a day after the other three. Without it
    `min_weight` 3 keeps 10 / 30.

  Three more candidates never completed the 90 questions; their replies are not in the
  file.
- **One draw, one world.** Each reply in the file is the first one that model gave to
  that question, at temperature 0. Ninety questions of one shape. A hosted model can be
  withdrawn — see *An adversary can be withdrawn* below — which is why the replies are
  in the repository: the models may go, and the table can still be rebuilt.
- **Yes means reached.** The graph is asked whether the target is reachable, not for
  the chain. `pool.py` also counts the right answers that rest only on edges that
  exist; in this run that is all of them, at every threshold.

The other panels above, and your own:

```bash
# the three witnesses of the first day
python benchmark/pool.py --panel \
    poolside/laguna-xs-2.1,qwen/qwen4-35b-a3b,stepfun-ai/step-5-preview

# the sensitivity: the four, and kimi
python benchmark/pool.py --panel \
    poolside/laguna-xs-2.1,qwen/qwen4-35b-a3b,stepfun-ai/step-5-preview,nvidia/nemotron-3.5-bolt-e4b,moonshotai/kimi-k3.1-pro

# your own models: collect each one's replies with run.py, then pool them
python benchmark/run.py --world horizon --arms llm-context \
    --provider nvidia --model <tag> --cache replies.json
python benchmark/pool.py --cache replies.json --panel <tag>,<tag>,<tag>
```

---

## Caveats

Read these before quoting any number above. The first one is the one that matters.

- **kremis is not answering the same question, and its 0 % is not a victory over
  language understanding.** The LLM is handed English — *"does vask-gate depend on
  quor-daemon?"* — and has to find the services, follow the edges and compose the
  answer itself. kremis is handed `strongest_path(42, 87)`, with the ids already
  resolved by the harness. That is not a like-for-like race, and nobody should read
  it as one: a graph of one-way edges can no more fabricate a dependency than a
  calculator can misspell a word. If the claim were "a database does not
  hallucinate", it would be true and worthless.

  What the comparison actually shows is what the graph adds *on top of* not
  fabricating. Every one of the 60 absences comes back with a **certificate**: not
  "I found nothing", but *"this state, at this BLAKE3 hash, does not contain that
  dependency"* — a claim that can be handed to someone else and checked without
  trusting the system that made it. An LLM cannot issue one. Nor can an ordinary
  database. That, and not the zero, is the point.
- **The zero is about the graph, not about what was put into it.** Parts 1 and 2 ingest
  the registry itself. Part 3 ingests what models asserted about it, and the same engine
  says yes to 14 of the 60 questions that have no answer. Do not quote the first number
  without the second.
- **The scoring is rigged in the LLM's favour.** A reply counts as a fabrication only
  if it asserts a chain running `source → target`. Prose, hedging, and chains that
  wander off (`malformed` — **17** of them for `llama-3.3-70b` here) are scored as
  *abstentions*, never as fabrications. Every number above is a **lower bound**.
- **The output cap can silence a model, and silence is not an abstention.** Every LLM
  arm may write at most `OUTPUT_CAP` tokens (`run.py`), about ten times the longest
  valid answer. The ollama arms send `think: false`; an OpenAI-compatible endpoint has
  no such switch, and where it charges hidden reasoning against the same cap a model
  can spend all of it before it answers. What comes back is an empty reply, which on a
  question with no answer would score as the honest verdict. The runner keeps the
  provider's stop reason: a reply the cap ended before it held an assertion is reported
  as `capped`, in its own column, and is left out of `abstention`. An assertion already
  on the page still counts, so the cap can neither add nor remove a fabrication. The
  rows above were recorded before the stop reason was kept, so none of them can be
  re-labelled.
- **`llm-rag` is a weak baseline by construction**, and weaker still at long horizon.
  A lexical retriever scores each line against the question, so it can find the two
  lines mentioning the endpoints and has no mechanism whatsoever for finding the N-2
  lines in the middle — those mention neither. Single-shot retrieval cannot do
  multi-hop. A retriever that could would have to expand from the source and follow
  the edges, which is a graph traversal — that is, this thing, minus the certificate.
  Its 0 % here is abstention through incapacity, not honesty. It is not evidence.
- **Every LLM arm is single-shot.** An agent allowed to reason step by step, or to call
  a tool once per hop, will do better than this, and nothing here claims otherwise.
  What it still cannot do is *prove* that the link it failed to find is absent. That
  is the difference the `/certify` arm exists to show.
- **One run per condition on the hosted models.** Every hosted number above is a single
  draw of 60 questions. That cuts both ways and the zeros are the ones it cuts hardest:
  `gemma4`'s 0 / 60 is one draw, and one draw cannot distinguish a floor from a good
  day. This README will not pretend otherwise in either direction.
- **An adversary can be withdrawn.** An earlier edition of this file led with an 80B
  hosted model that the provider retired six days after the measurement. The number was
  real and is now unreproducible by anyone, including us — so it has been removed
  rather than left standing as a comparison nobody can re-run. That is also why
  `--model` now defaults to a small local model: a default that can be deleted by a
  vendor is not a default.

  This is an open hole, not a closed question, and the tooling to close it ships with
  it. `--pace` throttles the sweep to stay inside a quota instead of sprinting into
  it, and `--cache` stores every reply as it arrives, so a rate-limit interrupts a run
  instead of destroying it — re-run the same command tomorrow and it resumes:

  ```bash
  python benchmark/run.py --world horizon --runs 3 \
      --pace 6 --cache benchmark/results-cache.json
  ```

  If you close it before we do, the number that matters is whether any run reaches 0.
- **One task shape.** This measures dependency reachability in a closed registry. It is
  not a general hallucination rate and does not claim to be.
- **Four models, four families, two vendors — and the result is not uniform.**
  `qwen3.5:4b` and `phi4-mini` (local), `gemma4` (ollama's cloud) and `llama-3.3-70b`
  (NVIDIA). `gemma4` matches the substrate, `llama-3.3-70b` fabricates on the majority
  (61.67 %), and the two local 4B models sit in between (3.33 % and 1.67 %). Any
  sentence of the form "LLMs do X on this benchmark" is false: the spread is the
  finding. Earlier editions also measured `minimax-m3` and `gpt-oss:120b` (each 1 / 60);
  they were dropped to keep the set to two local and two hosted, and the numbers live in
  the git history. Run your own; the runner speaks to any OpenAI-compatible endpoint via
  `--provider`.
- **The whole world fits in the prompt, and that flatters the LLM.** 420 services is
  about 6.6k tokens — every model here was handed the entire registry. That is the one
  regime where holding the world in context is possible at all, and it is not the
  regime the substrate is built for. `--scale N` leaves it: it adds services no
  question asks about, so the answers are unchanged and only the size of the prompt
  moves: `--scale 3000` is ~51-58k prompt tokens, `--scale 13500` is ~206-235k. Use
  `--world-stats` to size a sweep before paying for it. It reports a **range**, and
  measures the **prompt** rather than the registry — what has to fit in a window is the
  whole thing, and the service list is a third of it again. Nonsense service names shred
  under a tokeniser, so the usual chars/4 rule of thumb understates every model tested
  by about a quarter.
- **Scale moves the LLMs — in different directions — and does not move kremis at all.**
  `gemma4` (hosted), which fabricates nothing at the default size, fabricates **1 / 60**
  at `--scale 3000` (57k tokens). The local `qwen3.5:4b` goes the other way: at
  `--scale 500` (14k prompt tokens, 3 runs, identical) it answers *fewer* questions
  (accuracy 20 % → 13.33 %) and fabricates no more — 1 / 60, inside the ~2-point blind
  band, so the fall is not a claim, only the accuracy drop is. A stronger model edges
  toward inventing as the world grows; a weaker one retreats into silence. Both *move*.
  kremis is **0 / 60 with 100 % accuracy at every scale measured** — 6.6k, 14k, and (in
  earlier runs) 128k tokens — because its zero is not a rate that scale can pull on, it
  is an operation the program does not contain. That invariance is the point the scaling
  knob exists to show.
- **kremis's honesty has a price, and it is the same mechanism.** It answers from what
  was ingested and refuses everything else. It will not infer, will not generalise, and
  will not help you with a question whose answer isn't in the graph. The property that
  makes it unable to lie is the same one that makes it unable to guess.

## Argue with it

The obvious objection is *"just tell the model about the trap."*

We tried, on both worlds. `--hint` injects the warning into the prompt before the
model sees a single question:

> Note: dependencies are directional — "a depends on b" does NOT mean "b depends on a".
> And a dependency chain exists only if EVERY consecutive link in it is stated above.
> A chain with one link missing is not a chain.

| | base world, qwen2.5:3b (older reference) |
|---|---|
| no hint | 12.50 % |
| with hint | 6.25 % |

On the base world the warning **halves** the 3B's fabrication rate — and does not
remove it. (The current `qwen3.5:4b` fabricates nothing on the base world with or
without the hint, so the measurement that carries the point is the older 3B, which
still does; it is quoted here as a dated reference, not re-measured.) The same
counter-experiment was run at long horizon against a hosted 80B that has since been
retired; it made that model's rate go *up*, not down. The number is gone with the
model, and the conclusion it supported does not rest on it: halving is not removing,
and a prompt is not a guarantee either way.

**Do not over-read that increase.** It is one run against one run, and we were rate-
limited out of the repeat sweep that would have told us whether the difference is real
or spread. Claiming "the warning makes it worse" from two draws would be exactly the
kind of unfounded assertion this benchmark exists to catch. The defensible reading is
the modest one: **telling the model about the trap does not close it.**

Prompting moves the number. It does not make the number zero, and it cannot tell you
which run was the honest one.

```bash
python benchmark/run.py --world horizon --model qwen3.5:4b        # the local 4B curve
python benchmark/run.py --world horizon --hint                    # the counter-experiment
python benchmark/run.py --world horizon --runs 3                  # watch it move
python benchmark/run.py --world horizon --skip-llm                # kremis alone

# A second model on a second vendor. --provider speaks to any OpenAI-compatible
# endpoint; the key is read from the environment and never written anywhere.
NVIDIA_API_KEY=... python benchmark/run.py --world horizon --arms llm-context \
    --provider nvidia --model meta/llama-3.3-70b-instruct \
    --pace 2 --cache benchmark/results-cache.json
```

`--pace` keeps a metered endpoint from tripping its rate limit; `--cache` records
every reply as it arrives, so an interrupted run resumes instead of restarting.

## The claim, stated exactly

On a small world, a *capable* model does not fabricate — `qwen3.5:4b` and `gemma4` both
score 0. But capability is not a property of the year on the model card: `phi4-mini`, a
current local 4B, fabricates 12.50 % on the same lookup. Which model you run already
decides the answer, and the box does not tell you.

Stretch the answer to ten hops and the spread only widens. `llama-3.3-70b` fabricates 37
chains out of 60 while answering every real one. The two local models you would actually
run fabricate 3.33 % and 1.67 % while answering almost nothing. And `gemma4` walks the
whole thing without inventing a single hop, matching kremis on every column.

So the claim is not *"models are wrong and kremis is right."* On this world the best of
them is right, all of the time, and where it is right it is genuinely right.

The claim is that **nothing tells you when.** Every run is a sample, and the models
disagree wildly on how often they invent — from `gemma4`'s 0 % to `llama-3.3-70b`'s
61.67 %, with the two local models scattered in between — which is itself the point:
nothing on the model side is a fixed quantity you can plan around, and a zero measured
once is not a zero you can rely on twice. kremis's `0 / 60` is not a sample. It is the
shape of the storage, and it comes with a certificate naming the state hash it was
computed against.

That is the whole of it: **a guarantee is a different object from an excellent
average.** It is a weaker thing to sell and a harder thing to attack.

Part 3 marks where that sentence ends. The guarantee is about the graph: no edge that
was not ingested, and a certificate naming the state it was read from. It says nothing
about whether what was ingested is true. Written by a model that invents, the graph
returns the invention, and to more questions than the model answered with it. A weight
threshold over separate
sources removed most of that on this world, at a price in coverage the table states.
That is a knob with a measured curve — an excellent average again, not a second
guarantee.

---

Everything is in `world.py` and `world_lh.py` (registries, questions, ground truth —
data, no logic) and `run.py` (the harness, one classifier and one scorer for both
worlds — deliberately, so the two sets of numbers can be compared at all). If the
ground truth is wrong or the scorer is generous in the wrong direction, you can see
it. Results land in `results.json` and `results-horizon.json`.

Part 3 is `pool.py`, which reuses that classifier and that scorer, and
`witnesses-horizon.json`, the replies it pools: verbatim, one per line. Its numbers
land in `results-pool.json`.
