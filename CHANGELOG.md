# Changelog

## [0.1.1] - 2026-11-27

- Added Linux source-release CI for Rust tests, adapter builds, synthetic Fabric scans and redacted credential scans of Git history and the source archive.
- Added `./install.sh --build-only` for checkout-local builds and verified backups for the four qualified CCTestgrounds mods.

## [0.1.0] - 2026-11-25

### Added
- Read-only Prism Fabric static preflight CLI (`scan`, `coverage`, `explain`, `doctor`) integrating InterMed, Fabric Loader 0.20.1, and Uika differential + absolute symbolic linkage analysis (`mcpreflight/v2`).
- Deterministic JSON, JSONL, gzipped JSONL (`mtime=0`), and terminal reporting.
- Hash-bound repair capability (`repair plan`, `repair explain`, `repair build`, `repair verify`) with disjoint patch-composition verification for 4 qualified local artifacts:
  - `aerialhell-graveyard-invoker` (`FINAL_METHOD_OVERRIDE`, `--allow-local-adaptation`, CC BY-NC-SA 4.0 local-only Mixin `@Invoker` patch).
  - `graveyard-smoldering-light-guard` (`GRAVEYARD_SMOLDERING_LIGHT`, `--allow-local-adaptation`, GPL-3.0-only `SmolderingWood.light` `getOptionalValue(SMOLDERING).orElse(false)` guard resolving BL-3 with PFM `HerringbonePlankBlock`).
  - `reliable-gliders-emi-mitigation` (`ENTRYPOINT_CLASS_ABSENT`, MIT metadata-only `MITIGATION`).
  - `sophisticatedbackpacks-fluid-config-guard` (`SOPHISTICATED_FLUID_CONFIG`, `--allow-local-adaptation`, GPL-3.0 `Config.SERVER_SPEC.isLoaded()` guard resolving BL-4 with RebornCore `FluidContainerIngredient`).
  - `datasync` (`METHOD_DESCRIPTOR_MISMATCH`) remains strictly `PLAN_ONLY`.
- Isolated Linux Bubblewrap runtime validation (`validate probe`, `validate plan`, `validate run --sandbox --approve-runtime`, `validate report`, `repair validate`) with private `Xvfb`, Mesa `llvmpipe` software rendering, SDL3 X11 EGL support, 6 GiB bounded JVM heap, `-Xverify:all`, Mixin `Mob.class` export inspection, runtime crash classification (`RUNTIME_CRASH_OBSERVED`), and reviewed synthetic runtime fixture (`fixtures/runtime/`) covering entities, day/night/shade, SmolderingWood/PFM light & placement, gliders, EMI reload, and full world save/reload persistence.
- Complete release documentation: `PHASE4_REPORT.md`, `RELEASE_READINESS.md`, `INSTALL_AND_ROLLBACK.md`, `THIRD_PARTY_NOTICES.md`, `RUNTIME_VALIDATION.md`, `HANDOFF.md`.

### Security & Reliability
- Eliminated TOCTOU window in `patch_copy()` via private `0700` staging before `mcpreflight_repair::verify()`.
- Enforced symbolic regression gate (`new == 0`) with fixtures present and disjoint source-JAR patch composition.
- Verified real kernel `--disable-userns`, IPv4/IPv6 route absence, host GPU/display/DBus hiding, sensitive env-var scrubbing, and Xvfb/Mesa software rendering in `validate probe`.
- Verified end-to-end 143-mod CCTestgrounds runtime qualification (`run-8yBfZp`, 9/9 applicable fixture cases `PASS`) with all 3,023 production files unchanged.
