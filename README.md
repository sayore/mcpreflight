# Minecraft Static Preflight

`mcpreflight` is a Linux CLI for read-only static preflight of a local Prism Fabric client. The project owns analysis orchestration and reporting. Prism owns the instance configuration, Fabric owns provider selection and Class Tweaker semantics, InterMed owns pack diagnostics, and Uika owns JVM regression analysis.

## Install

```sh
./install.sh
```

Requires Linux, Rust 1.94+, Cargo, Git, curl, patch, SHA-256 tooling and a JDK with `javac` (JDK 25 for the acceptance suite). The one-time installation fetches pinned public dependencies without authentication, validates Maven artifacts by SHA-256, builds the CLI, and symlinks `~/.local/bin/mcpreflight` to this project's release binary. Re-run the script to rebuild the pinned Uika bridge on updates. Keep the project directory in place after installing.

## Test a source release

Run these commands from a clean checkout. The acceptance suite creates a temporary Prism instance and generates its own test JARs.

```sh
cargo test --locked --workspace
./install.sh --build-only
python3 tests/acceptance.py
```

GitHub Actions runs these checks on pushes and pull requests and scans Git history and the source archive for credentials. Distribute the Git source archive. Build products, downloaded components, game files and locally adapted mods stay on the operator's machine. The separate runtime qualification procedure is in [RUNTIME_VALIDATION.md](RUNTIME_VALIDATION.md).

```sh
mcpreflight doctor
mcpreflight scan /path/to/prism-instance
mcpreflight scan . --format json
mcpreflight scan . --format terminal
mcpreflight scan . --detail summary
mcpreflight scan . --detail full --format jsonl --compress > preflight.jsonl.gz
mcpreflight explain FINAL_METHOD_OVERRIDE
mcpreflight coverage .
```

## Repair artifacts

For the isolated runtime workflow and approval boundary, see [RUNTIME_VALIDATION.md](RUNTIME_VALIDATION.md).

```sh
mcpreflight repair plan /path/to/prism-instance
mcpreflight repair explain FINAL_METHOD_OVERRIDE
mcpreflight repair build ENTRYPOINT_CLASS_ABSENT --instance /path/to/prism-instance --output "$PWD/patches"
mcpreflight repair build FINAL_METHOD_OVERRIDE --instance /path/to/prism-instance --output "$PWD/patches" --allow-local-adaptation
mcpreflight repair verify "$PWD/patches/reliable-gliders-emi-mitigation"
mcpreflight repair verify "$PWD/patches/aerialhell-graveyard-invoker"
```

The repair crate separates planning from artifact generation:

- `ENTRYPOINT_CLASS_ABSENT` (`reliable-gliders-emi-mitigation`): pinned to Reliable Gliders 2.1.1+26.3 SHA-256. Removes only its missing optional EMI declaration from `fabric.mod.json`, preserves all 33 classfile and resource bytes and keeps the MIT notice. This is a `MITIGATION` and does not implement an EMI integration.
- `FINAL_METHOD_OVERRIDE` (`aerialhell-graveyard-invoker`): pinned to Aerial Hell 0.7.9 SHA-256. Refused by default; requires `--allow-local-adaptation` acknowledging CC BY-NC-SA 4.0 local-only non-redistributable adaptation. Removes only `accessible method net/minecraft/world/entity/Mob isSunBurnTick ()Z` from `aerialhell.classtweaker`, adds `MobSunBurnInvoker` (`@Mixin(Mob.class)` + `@Invoker("isSunBurnTick")`) to `aerialhell.mixins.json`, and rewrites only `ShadowTrollEntity.aiStep()V`. Graveyard remains unmodified.
- `METHOD_DESCRIPTOR_MISMATCH` (`datasync`): `PLAN_ONLY`. Build is unconditionally refused because authentication semantics and license prerequisites are not met.

Source archives remain untouched in place. `repair verify` re-derives exact replacement bytes from the original archive, rejects tampering, and reports that runtime verification is pending until an explicitly authorized sandbox run completes. Output paths within either the Minecraft or Prism instance are rejected. No command applies a repair or loads installed mods without explicit runtime approval.

Scan inputs may point at either the instance root or its Minecraft directory. `MCPREFLIGHT_PRISM_HOME` can identify a nonstandard host Prism installation with already installed metadata and libraries. Fabric Loader 0.20.1 and Minecraft 26.3 are the qualified combination. The scan uses the instance's configured local JDK when available. Only scan instances and host Java installations you trust. The host toolchain is part of the execution environment; mod archives are analysis data.

## Result and exit contract

| Code | Meaning |
| --- | --- |
| 0 | Complete analysis with zero confirmed start blockers. |
| 1 | At least one confirmed start blocker. Coverage gaps remain in the report. |
| 2 | Analysis is incomplete or failed, with no confirmed blocker taking precedence. |

The JSON object uses schema `mcpreflight/v2`. Findings, providers, coverage, and detailed evidence use independent sections. The original Fabric resolver decides whether duplicate candidates actually prevent selection. Mixin and broader inventory observations carry no startup-blocker verdict on their own. The current implementation always reports some coverage gaps, so a scan without a confirmed blocker exits 2.

| Detail | Content |
| --- | --- |
| `summary` | Confirmed blockers, counters and aggregate coverage |
| `standard` (default) | All promoted findings, selected providers, aggregate coverage and selected dependency or actionable Mixin observations |
| `full` | All promoted findings, selected providers, grouped reference coverage and every emitted InterMed or unresolved-symbol evidence record |

In full JSON the `raw` arrays are lookup tables. Zero-based `source_id` and `provider_id` refer to `linkage_artifacts`, `symbol_id` to `linkage_symbols`, and `evidence_id` to `intermed_evidence`. `occurrences` retains multiplicity. Missing provider IDs mean no selected owner was found. JSONL emits typed records with table row IDs. Gzip uses a fixed header timestamp. `coverage .` emits groupings with inline provider provenance for independent analysis.

An existing crash stack can corroborate an exact final-method override reproduced statically. Uika findings that lack load-path evidence are conditional. Absent default-adapter startup entrypoints and Fabric resolution errors are reported independently.

## Composition and read-only boundary

- InterMed is invoked with local inputs, embedded core rules, and a cache outside the instance. The output projects relevant findings into reproducible fields.
- The Java bridge calls the pinned original Fabric metadata discovery, resolver, Class Tweaker reader and ASM class visitor. Embedded selected archives and bytecode views are materialized in a transient directory outside the instance. The reflection proxies expose only the EnvType and built-in metadata needed to resolve local candidates. No mod classes are on the bridge execution classpath.
- Uika compares the original and transformed symbol views. The additional bridge reads Uika's open differential verdict stream and performs an absolute symbolic pass using Uika's original scanner, API index and member resolution. A small overlay enables unrestricted extraction and streams only open differential verdicts. It is applied to a temporary build copy. JRT, selected mod archives, Minecraft and Prism libraries are read as data.
- A content hash over analysis inputs, installed components, and configuration keys the normalized report. InterMed also has a per-artifact incremental cache. Transient paths are discarded or normalized. Component execution failures are not cached.
- Analysis uses preinstalled local files only. Installing dependencies requires network access. No automatic repair, mod launch, or arbitrary Mixin plugin execution is part of preflight.

## Known gaps

The absolute pass covers symbolic class and member lookup, owner kind, instantiation shape and static/instance expectations. Its resolution counters describe individual references in the selected symbolic scope. They do not prove startup reachability, protected access, bytecode verifier behavior, bootstrap linkage, runtime classloader order or plugin-provided classes. A missing class with a matching absent soft Fabric dependency is marked `OPTIONAL_CANDIDATE` only when the dependency ID is an owner namespace component. This is evidence of a possible integration, not proof of a runtime guard. Other absent symbols are conditional on reaching the reference and on transformations not reproduced here. Open supertype and unverified signature-polymorphic cases remain unknown.

Phase 3 attributes reported references to ASM instruction, descriptor, annotation, bootstrap and inheritance sites where available. The full report groups individual evidence by source artifact, class and symbol. Resolved signature-polymorphic `invokevirtual` references are matched against actual native varargs declarations in the selected JDK. Direct Fabric `isModLoaded` branches can be proven to dominate attributed sites in the same method. Interprocedural guards, Mixin refmap remapping and arbitrary configuration plugins remain outside that proof. The Mixin catalog uses selected client/common declarations, concrete `@Unique` methods and non-shadow fields. It reports candidate members and plugin conditions without injecting or loading them.

InterMed's Mixin analysis reports plausible target and injection issues. The actual ordering, bytecode and side effects of arbitrary plugins, transformer chains, custom loaders, remapping, module and classloader access, and dedicated-server behavior are outside this execution boundary. Prism Linux rule evaluation is conservative when launch features or nontrivial OS conditions are present. Native and JDK image details are not a claim of linkage equivalence.

## Verification

```sh
cargo test --locked --offline
python3 tests/acceptance.py
python3 tests/acceptance.py /path/to/CCTestgrounds/minecraft
python3 tests/repair_acceptance.py /path/to/CCTestgrounds/minecraft /outside/instance/report-directory
```

The acceptance harness compiles and reads synthetic major-69 classes, validates the actual Fabric class-tweaker rule and causal flags, checks duplicate and nested-provider selection, avoids false optional blockers, and exercises missing class, method and entrypoint detection. It compares two cold outputs plus a cached result, verifies JSONL gzip determinism, and hashes fixture files before and after each scan. The optional instance argument tests the real Graveyard and Aerial Hell JARs as data.

Aktenordner and Agentwerk discovery were attempted during implementation. In the development environment the installed tools fail to resolve their own workspace packages. The repository includes discovery records under `.werk`.
