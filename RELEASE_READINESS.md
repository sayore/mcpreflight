# mcpreflight 0.1.0 — Release Readiness & Gate Decision

Datum: 2026-11-25  
Aktueller Git-Tag: `v0.1.0-rc1` (kein finaler `v0.1.0`-Tag wegen offenem CCTestgrounds-Runtime-Blocker)

## Gate-Entscheidung

- **`mcpreflight` CLI + Sandbox + Aerial-Hell-/Reliable-Gliders-Reparaturen**: **QUALIFIZIERT (`v0.1.0-rc1`)**.
- **Finaler Tag `v0.1.0` (spielbarer vollständiger CCTestgrounds-Modbestand)**: **NO-GO — verbleibt auf `v0.1.0-rc1`**.

## Behobene Blocker seit dem Engineering Review

- **BL-1 (Runtime-Validierung & Patch-Qualifikation)**:
  - Bubblewrap-Sandbox + Xvfb/Mesa `llvmpipe` + SDL3 X11 EGL vollständig qualifiziert.
  - `aerialhell-graveyard-invoker` dynamisch qualifiziert (`run-aAAO48` Reproduktion, `run-7Em665` 4/4 Behavior-Fixtures `PASS`, `Mob.class` `vanilla_is_private: true` + `invoker_present: true`, `0` JVM-Fehler unter `-Xverify:all`).
  - `reliable-gliders-emi-mitigation` als `MITIGATION` dynamisch qualifiziert (`run-7Em665`: Crafting & Gliding `PASS`, EMI nicht in CCTestgrounds installiert).
  - `datasync` verbleibt strikt `PLAN_ONLY`.
- **BL-2 (Git-Baseline)**:
  - Initialer Commit `c3db5f7` + lokaler Tag `v0.1.0-rc1` erstellt; `.gitignore` und `THIRD_PARTY_NOTICES.md` vervollständigt.

## Offener Release-Blocker für `v0.1.0`

- **BL-3 (Kritisch — Vollständiger CCTestgrounds-Modbestand nicht startfähig: `pfm 1.5.1` × `graveyard 4.0.0+mc26.3`)**:
  - **Evidenz**: Vollständiger 143-Mod-Lauf (`run-l8jG9t`) und isolierte 5-Mod-Reproduktion (`run-G7AsAd`, `RUNTIME_CRASH_OBSERVED`, Exit 1).
  - **Ursache**: `com.unlikepaladin.pfm.blocks.HerringbonePlankBlock` kopiert `BlockBehaviour.Properties` von `com.lion.graveyard.blocks.SmolderingWood`, dessen `light(BlockState)`-Lambda `state.getValue(SMOLDERING)` ohne `hasProperty`-Prüfung aufruft → `IllegalArgumentException` im `client`-Entrypoint von `pfm`.
  - **Nächster konkreter Arbeitsschritt**: Upstream-Update von Graveyard (`GPL-3.0-only`, `state.getOptionalValue(SMOLDERING).orElse(false)`) oder PFM (`LGPL-3.0-only`, Property-Filter / Block-Ausschluss für `graveyard:smoldering_wood`) beschaffen bzw. eine lizenzkonforme, geprüfte Reparaturstrategie entwickeln und `run-l8jG9t` danach erneut im vollständigen CCTestgrounds-Bestand qualifizieren.

## Verifizierte Regressionstests

- `./install.sh` + `mcpreflight doctor`: PASS
- `cargo test --locked --offline`: PASS (3/3 Tests inkl. `runtime_crash_classifier_detects_entrypoint_exceptions` und `sandbox_probe_enforces_isolation_and_xvfb_mesa`)
- `tests/acceptance.py`: PASS
- `tests/repair_acceptance.py`: PASS (`3023` Produktionsdateien unverändert)
- `tests/validation_acceptance.py`: PASS (`3023` Produktionsdateien unverändert)
