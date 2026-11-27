# Third-Party Components & License Boundaries

`mcpreflight` itself is licensed under the MIT License (see [LICENSE](LICENSE)). No third-party binaries, Minecraft game JARs, or mod archives are committed to this repository.

## Pinned Analysis Components (fetched by `install.sh`)

| Component | Version / Revision | Purpose | License / Source |
| --- | --- | --- | --- |
| InterMed | `7d90f2e557a2eb6fe954fad51d8454da913c5252` | Static Fabric pack & Mixin diagnostics | Upstream `github.com/jarettr/InterMed` (cloned into `.components/source/intermed`) |
| Uika | `96742806d7d9855e8281422be7b5d85ff3d4e7d9` | JVM bytecode differential & symbolic linkage scanner | Upstream `github.com/exoego/uika` (cloned into `.components/source/uika`, local overlay in `adapters/uika/`) |
| Fabric Loader | `0.20.1` | Official metadata discovery, resolver & Class Tweaker semantics | Apache-2.0 (`maven.fabricmc.net`, SHA-256 pinned in `adapters/fabric/artifacts.tsv`) |
| OW2 ASM | `9.10.1` (`asm`, `asm-tree`, `asm-commons`, `asm-analysis`) | Bytecode inspection & deterministic Invoker patching | BSD-3-Clause (`repo1.maven.org`, SHA-256 pinned in `adapters/fabric/artifacts.tsv`) |
| Google Gson | `2.14.0` | JSON serialization in Java adapters | Apache-2.0 (`repo1.maven.org`, SHA-256 pinned in `adapters/fabric/artifacts.tsv`) |

The pinned InterMed source declares MIT in its LICENSE. The pinned Uika Java CLI declares Apache License 2.0 in its publication metadata (`cli-java/build.gradle.kts`). The local patch modifies its scanner to support absolute linkage analysis. The accompanying [Apache License 2.0](adapters/uika/LICENSE-APACHE-2.0.txt) covers upstream portions of that patch.

## Rust Workspace Crates

Managed and locked via `Cargo.lock` (`anyhow`, `clap`, `flate2`, `serde`, `serde_json`, `sha2`, `tempfile`, `zip` — standard MIT / Apache-2.0 ecosystem crates).

## Host Runtime & Sandbox Tools (not bundled)

- Linux `bubblewrap` (`bwrap`), `prlimit`, `timeout`
- `Xvfb` and Mesa (`llvmpipe` software renderer)
- Host JDK 25 (e.g., Eclipse Temurin)

## Analyzed Target Mod License Boundaries

`mcpreflight` treats Minecraft and mod archives as read-only analysis inputs and never redistributes game or mod binaries:

- **Reliable Gliders (`2.1.1+26.3`)**: Declares **MIT** (embedded `LICENSE_Reliable Gliders` preserved). `reliable-gliders-emi-mitigation` emits a local metadata-only mitigation outside the production instance.
- **Aerial Hell (`0.7.9`)**: Declares **CC BY-NC-SA 4.0** (`Creative Commons : Attribution-NonCommercial-ShareAlike 4.0`). `aerialhell-graveyard-invoker` requires `--allow-local-adaptation` and is strictly marked `LOCAL_NON_REDISTRIBUTABLE_ONLY` (local personal adaptation only; do not redistribute).
- **Graveyard (`4.0.0+mc26.3`)**: Declares **GPL-3.0-only**. Graveyard is **never modified** by `mcpreflight`.
- **StrawberryLib / DataSync (`datasync-minecraft-26.1-fabric-0.11.0.jar`)**: Declared upstream license reserves rights. Strictly `PLAN_ONLY`; no modified bytes are generated or distributed.
