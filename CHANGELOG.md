# Changelog

## [0.1.0-rc1] - 2026-11-25

### Added
- Read-only Prism Fabric static preflight CLI (`scan`, `coverage`, `explain`, `doctor`) integrating InterMed, Fabric Loader 0.20.1, and Uika differential + absolute symbolic linkage analysis.
- Deterministic JSON, JSONL, gzipped JSONL, and terminal reporting (`mcpreflight/v2`).
- Hash-bound repair capability (`repair plan`, `repair explain`, `repair build`, `repair verify`) for:
  - `reliable-gliders-emi-mitigation` (`ENTRYPOINT_CLASS_ABSENT`, MIT metadata mitigation).
  - `aerialhell-graveyard-invoker` (`FINAL_METHOD_OVERRIDE`, `--allow-local-adaptation`, CC BY-NC-SA 4.0 local-only non-redistributable Mixin `@Invoker` patch via ASM).
  - `datasync` (`METHOD_DESCRIPTOR_MISMATCH`, strictly `PLAN_ONLY`).
- Isolated Linux Bubblewrap runtime validation capability (`validate probe`, `validate plan`, `validate run --sandbox --approve-runtime`, `validate report`, `repair validate`) with private `Xvfb`, Mesa `llvmpipe` software rendering, SDL3 X11 EGL support, `-Xverify:all`, Mixin class export inspection (`Mob.class`), and reviewed synthetic runtime fixture (`fixtures/runtime/`).
- Runtime crash classification (`RUNTIME_CRASH_OBSERVED`) for non-linkage mod entrypoint crashes.
- Comprehensive documentation: `README.md`, `RUNTIME_VALIDATION.md`, `PHASE4_REPORT.md`, `RELEASE_READINESS.md`, `INSTALL_AND_ROLLBACK.md`, `THIRD_PARTY_NOTICES.md`, and `HANDOFF.md`.

### Security & Reliability Fixes (Engineering Review)
- Eliminated TOCTOU window in `patch_copy()` by copying patch artifacts into private `0700` run storage before `mcpreflight_repair::verify()`.
- Enforced symbolic regression gate (`new == 0`) even when a runtime fixture is supplied (excluding only `mcpreflight_runtime_fixture`).
- Added real kernel enforcement checks for `--disable-userns`, IPv6 routes, host GPU/display/DBus hiding, sensitive env-var scrubbing, and Xvfb/Mesa `llvmpipe` rendering in `validate probe`.
- Added explicit child + Xvfb signal forwarding in `launch.sh` for clean process teardown.
- Included `.components/repair/AerialHellInvokerPatch.class` in `mcpreflight doctor` component verification.

### Known Blockers (Preventing final `0.1.0` tag)
- Full 143-mod CCTestgrounds runtime startup is blocked by a newly discovered conflict between Paladin's Furniture Mod (`pfm 1.5.1`) and Graveyard (`4.0.0+mc26.3`, `SmolderingWood.light` missing `hasProperty` check), isolated and reproduced in `run-G7AsAd`.
