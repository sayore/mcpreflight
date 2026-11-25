# Isolated runtime validation

Runtime validation reuses the static scanner and the hash-bound repair verifier. It never modifies the supplied Prism instance. The launch adapter targets the locally inspected Linux Minecraft 26.3 and Fabric Loader 0.20.1 combination.

```sh
mcpreflight validate plan /path/to/instance
mcpreflight validate probe
mcpreflight repair validate reliable-gliders-emi-mitigation --artifact /outside/instance/patches/reliable-gliders-emi-mitigation
mcpreflight repair validate aerialhell-graveyard-invoker --artifact /outside/instance/patches/aerialhell-graveyard-invoker
mcpreflight validate report RUN_ID
```

`plan` records the existing static baseline and runs the synthetic isolation probe (including private `Xvfb` + Mesa `llvmpipe` software-renderer verification and nested `userns` denial). The probe uses system commands and synthetic data and never launches Minecraft. `repair validate` verifies the selected artifact statically unless supplied explicit runtime approval. DataSync remains `PLAN_ONLY` with no executable repair recipe.

An explicitly authorized run requires both `--sandbox` and `--approve-runtime`. One or more `--patch` artifacts may be supplied (copied into private run storage before `repair verify` to prevent TOCTOU) alongside an optional `--timeout-seconds` (30–300, default 120) and reviewed fixture JAR:

```sh
mcpreflight validate run /path/to/separate/test-instance --sandbox --approve-runtime
mcpreflight validate run /path/to/separate/test-instance --sandbox --approve-runtime \
  --patch /outside/instance/patches/aerialhell-graveyard-invoker \
  --patch /outside/instance/patches/reliable-gliders-emi-mitigation \
  --fixture /outside/instance/mcpreflight-runtime-fixture.jar --fixture-sha256 REVIEWED_SHA256
```

`--approve-runtime` authorizes execution of staged mods in that run. Flag-free invocations fail before launch. No unrestricted fallback is available. Holding a static artifact never authorizes launch. There is no automatic installation into the supplied instance or into another live Prism profile.

## Sandbox boundary

- Bubblewrap launches new user, PID, mount and network namespaces with all capabilities dropped, further user namespaces disabled, a read-only synthetic root, a private procfs and a minimal synthetic devices mount. The launcher drops the inherited environment and standard input.
- The guest gets selected local JARs, public runtime assets, a trusted local JDK and standard system binaries, libraries and shared data read-only. Source mods are pinned to per-run mount paths under `/production/mods`. The local replacement, if selected, is copied to separate state and mounted read-only in staging. Production configs, logs, worlds, launcher accounts, host home, browser profiles, SSH material, host display and desktop sockets are absent.
- The network namespace has no external route or host socket mounts. Local communications inside the namespace remain possible. Minecraft receives a synthetic identity and dummy token. The adapter supplies no real account data and downloads no missing inputs.
- The guest work directory is separate from the host-owned report directory. Private `/tmp` and `/run` are ephemeral. Guest class exports and fixture result files are treated as untrusted. Mob disassembly runs in a second constrained sandbox. State is stored under `$XDG_STATE_HOME/mcpreflight/validation/run-*` or the matching default under `~/.local/state`.
- Private Xvfb uses the Mesa software profile, a private Unix socket and disabled TCP listening. A host GPU, real display backend, desktop integration or hardware performance cannot be qualified in this mode.
- The watchdog sends TERM after 120 seconds, followed by a five-second kill grace period. The PID namespace and parent-death handling contain background processes. Limits include 3 GiB heap, 12 GiB virtual address space per process, 115 CPU seconds per process, 1,024 descriptors, 384 processes per UID, 32 MiB per file and no core file. This is not an aggregate cgroup memory or disk quota. Kernel crashes, kernel escape bugs and aggregate resource exhaustion remain outside this boundary.

## Evidence and fixtures

The pipeline hashes production inputs, scans the original, prepares a separate fresh profile, scans the staged artifact and compares normalized symbolic evidence. New symbolic evidence blocks launch. For a patch run, a known unrelated startup blocker also blocks launch. The confirmed Graveyard blocker on the full CCTestgrounds baseline therefore prevents using that baseline to qualify the unrelated Reliable Gliders mitigation.

An approved run enables `-Xverify:all` and requests Mixin class export. The report records JVM errors, export hashes and observability markers from initialization. Export absence is inconclusive. Xverify only covers classes defined in the run. A process exit or title-screen marker cannot qualify a repair. After process termination the tool checks the production tree and its Prism config hashes again. If the process is externally killed before the report completes, no integrity conclusion is available.

An explicitly named fixture JAR must be outside production and accompanied by its reviewed SHA-256. It is included in static staging and then is mounted read-only. To report behavior, the fixture writes `mcpreflight-fixture-result.json` in its synthetic game directory. The accepted result format is:

```json
{"schema":"mcpreflight-synthetic-fixture/v1","cases":[
  {"id":"reliable_gliders.gliding","status":"PASS"}
]}
```

Permitted statuses are `PASS`, `FAIL` and `SKIP`. Duplicates, unknown cases and oversized or escaping paths are rejected. Reports show missing case IDs and mark accepted guest observations as self-reported. The fixture must be independently reviewed. No ready in-game fixture is distributed in this phase.

| Candidate | Required fixture observations |
| --- | --- |
| Aerial Hell + Graveyard | `aerialhell.graveyard.entity_registration`, `aerialhell.graveyard.mixin_bridge`, `aerialhell.shadow_troll.day_night_shade`, `graveyard.hostile_entity.day_night_shade`. Verify that transformed `Mob` keeps the private original method and distinct invoker, both entity types can be instantiated, and day/night and shade still exercise the right branch per entity. The standalone source prototype does not satisfy the replacement artifact prerequisite. |
| Reliable Gliders mitigation | `reliable_gliders.emi_reload`, `reliable_gliders.conventional_crafting`, `reliable_gliders.gliding`. Require successful EMI reload without the missing class, deterministic recipe availability and flight in a synthetic world. |
| Reliable Gliders replacement plugin | `reliable_gliders.emi_anvil` in a separately approved test. Check that the intended repair recipe appears exactly once and inputs are correct. The metadata mitigation does not restore it. |
| DataSync | PLAN_ONLY. No active fixture tests or requests to real authentication services. |

The CLI stores static results, dynamic observations and integrity results separately. Runs with unresolved qualification exit 2. Observed linkage or verifier errors and an integrity mismatch exit 1. Rollback discards the separate state and preserves the original JAR and its manifest hash. No artifact is promoted automatically.

## Verification without launching Minecraft

```sh
cargo test --offline --locked
python3 tests/acceptance.py /path/to/CCTestgrounds/minecraft
python3 tests/validation_acceptance.py /path/to/CCTestgrounds/minecraft /outside/instance/patches /outside/instance/report
```

The last harness tests the actual namespace boundaries, credential-path visibility, read-only writes, watchdog cleanup, approval gate, persisted report retrieval and static patch validation. It compares the production tree before and after.
