# Search benchmark plan

The first harness (`just benchmark`) generates deterministic filename/path
candidates in memory, compiles each query once, warms up, runs ten samples,
reports minimum and nearest-rank p50/p95 times and checks stable results.
Default sizes: 100, 10,000, 100,000 and 1,000,000 candidates. Compare auto
planning with forced top-k at small sizes, and smart with explicit modes. No timings are claimed
until the harness runs on a real host. Ten runs are a smoke baseline, not
statistically robust tail-latency characterization.

```sh
cargo run --locked --release -p rust-common-search --example benchmark -- 100 10000 100000 1000000
```

Record CPU, OS, compiler version, commit, configuration, candidate count,
query mode and result limit. Increase runs and include memory and input
latency when the next search implementations arrive. Separate index creation,
first useful snapshot, full evaluation, cancellation, query refinement and
total interaction latency. Test 1,000 to 10,000,000 candidates under explicit
memory limits; include Unicode, long paths, no matches, common prefixes,
adversarial queries, repeated words, real project directories and buffer words.

For fzf comparison, freeze a shared input corpus, use equivalent query semantics
and result limits, record versions and run identical workloads. Compare
end-to-end CLI overhead separately from in-memory scoring, and compare
top-ranked relevance against a reviewed fixture; different query modes are
not a fair speed comparison. Do not compare a full sort with a top-k path
without reporting the distinction. Treat fzf as a reference, not a dependency.


Quality fixtures must include expected top hits and ranking, ambiguous names,
initials, Unicode, path-leaf versus directory matches, exact completion,
no-match and short queries. Measure relevance (e.g. top-k recall and rank
of intended result) as well as time to first useful hit and full completion.
Benchmark size and byte volume independently and compare indexed versus
cold discovery, tiny buffers versus multi-file projects. No default policy
or planner threshold is considered optimal without evidence.


## Concurrent native comparison

The test lab now logs fzf and fd on the same raw user query and candidate
snapshot. This measures native usability rather than translated regex/glob
equivalence. In the automatic suite only Smart runs invoke the comparison;
the original Selio matching baseline is also measured. Native CLI time
includes process startup and all output; fd mirror preparation is separately
measured and never included in the measured match time. The fd comparison
does not measure traversal of the original disk. First observed native output
is not necessarily the first relevant result (and fd is not ranked).
Separate isolated CPU/RSS and true cold filesystem benchmarks are future
work; do not make a relative speed claim from concurrent elapsed times alone.

## Prepared corpus optimization

Run `just lab-incremental` for the one-million-name incremental sequence.
It measures preparation time and approximate retained index bytes (not
process RSS), indexed and non-indexed elapsed times, filter reuse,
candidates considered, first preview latency and final progressive
latency. Assert complete results identical for all three execution paths.
The non-indexed path also benefits from bounded per-query correction
memoization; compare against an earlier version's measurements to isolate
the improvement. Preview latency is absent when there were no previews.
Progressive measurement follows the indexed pass (warm filter); it is not
a cold-start preview benchmark. The standard fixed test suite also covers
Smart case distinctions and runs native comparisons where available.

The incremental example retains the previous twenty one-million-item
queries, then adds a separate deep-path synthetic workload (up to 200000
items, Strict policy) with repeated parents, long folder names, Unicode,
compound extensions and typo/no-match queries. Report the standalone
scalar count timing, indexed time, considered candidates, progressive time
and first preview; assert equal counts and indexed/progressive results.
Scalar counting intentionally does not sort, so its time is not a like-for-like
full-search benchmark. The original twenty searches remain comparable to
prior logs. Real filesystem scans may now have fewer candidates because
the default optional exclusions expanded; compare matching speed on fixed
corpora before attributing real-data speedups solely to the algorithm.

Incremental benchmarks now additionally report workers, warm_serial_ms,
warm_auto_ms and warm_workers. The paired warm comparison uses identical
corpus snapshots, policy and filter; three samples per execution mode with
alternating order, median reported. It asserts serial/parallel results
identical. Earlier cached_ms still includes cold/refined filter work when
applicable. Streaming full_ms remains serial, with no prepared index.
Automatic worker selection depends on available logical cores; do not
infer a speedup without measurements. New completion case scenarios are
separate additions; all previous cases remain in the automatic suite.

A third workload uses up to 150000 synthetic identifiers plus simulated
provider priority/frequency, comparing streaming, prepared and progressive
Completion for lowercase and mixed-case queries. All three must produce
the identical final ranked result. Timings are matching only, not project
file discovery or word tokenization.


## Stabilization benchmark

Run both `just lab-incremental` (current default) and
`just lab-incremental-reference` (old strict/Smart Case semantic policy,
current code). Compare the latter with previous million-candidate logs
only when counts agree. Run in isolation, record first preview, cold and
warm serial/parallel time, preparation and approximate index memory.
The default policy no longer changes with size, so old default counts
need not be identical. Measure quality and negative examples separately.
The lab records presentation separately, and logs raw and equivalent
suffix CLI comparisons separately. Do not mix subprocess startup and
mirror construction with in-process ranking when claiming throughput.

Run `just lab-words-revisions` to check incremental source replacement and
owned snapshot construction on a 1000-document project, against an independent
full retokenization/merge oracle. The oracle is not the previous index's speed
baseline. Report update and snapshot times separately.

### Broad regex and multi-term regression

Run `just lab-quality` to measure a fixed 300,000-path workload (three
repetitions per policy; median, min and max; preparation separate).
Serial, explicit two-worker and automatic execution are measured, with
and without progressive results. All runs must have the same count
and ordered top 10,000 for the same query and sort. Use the same host,
build settings and corpus size for before/after timings. Run
`just lab-home` separately to confirm real-path quality and latency.
