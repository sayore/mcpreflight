# mcpreflight — Handoff & Recovery Status

Zuletzt aktualisiert: 2026-11-25 (nach autorisierter Phase-4-Runtime-Qualifikation)

## 1. Aktueller Implementierungsstand

- **Repository**: `/home/ameliek/repos/mcpreflight` (Git-Tag `v0.1.0-rc1` auf `main`; verbleibt auf RC-Stand wegen offenem CCTestgrounds-Blocker BL-3).
- **Installierte CLI**: `~/.local/bin/mcpreflight` -> `/home/ameliek/repos/mcpreflight/target/release/mcpreflight`
- **Dynamische Phase-4-Qualifikation (freigegeben & ausgeführt)**:
  - **Sandbox + SDL3 X11 EGL (`launch.sh`)**: `SDL_VIDEO_DRIVER=x11`, `SDL_VIDEO_FORCE_EGL=1`, `XDG_RUNTIME_DIR=/run` ermöglicht vollständigen Minecraft-26.3-Start unter privatem `Xvfb` + Mesa `llvmpipe` ohne GPU/Host-Display.
  - **Aerial Hell × Graveyard (`aerialhell-graveyard-invoker`)**: **DYNAMISCH QUALIFIZIERT** (`run-aAAO48` Reproduktion; `run-7Em665`: `Mob.class` `vanilla_is_private: true` + `invoker_present: true`, `0` JVM-Fehler unter `-Xverify:all`, 4/4 Fixture-Fälle `PASS`).
  - **Reliable Gliders (`reliable-gliders-emi-mitigation`)**: **DYNAMISCH QUALIFIZIERT ALS MITIGATION** (`run-7Em665`: Crafting & Gliding `PASS`; EMI nicht in CCTestgrounds installiert, JEI im Einsatz).
  - **StrawberryLib / DataSync**: Bleibt strikt **`PLAN_ONLY`**.
  - **Vollständiges CCTestgrounds (143 Mods, `run-l8jG9t`)**: Aerial Hell × Graveyard bestand ohne Linkage-Fehler; neuer Runtime-Blocker **PFM 1.5.1 × Graveyard 4.0.0** (`SmolderingWood.light` → `IllegalArgumentException`) entdeckt und in `run-G7AsAd` isoliert reproduziert.
  - **Crash-Klassifikation (`crates/validation/src/lib.rs`)**: Erfasst Entrypoint-/Runtime-Crashes nun explizit als `RUNTIME_CRASH_OBSERVED` (Exit 1) inkl. neuem Unit-Test.

## 2. Offener Release-Blocker (BL-3)

- **PFM 1.5.1 (`LGPL-3.0-only`) × Graveyard 4.0.0+mc26.3 (`GPL-3.0-only`)**: `HerringbonePlankBlock` kopiert `BlockBehaviour.Properties` von `SmolderingWood`, dessen `light()`-Lambda `state.getValue(SMOLDERING)` ohne `hasProperty`-Prüfung aufruft.
- **Nächster konkreter Arbeitsschritt**: Upstream-Fix für Graveyard (`SmolderingWood.light` mit `getOptionalValue`) oder PFM beschaffen/prüfen, anschließend vollständiges CCTestgrounds erneut in der Bubblewrap-Sandbox validieren und bei Erfolg `v0.1.0` lokal taggen.

## 3. Artefaktpfade

- Berichte & Doku im Repo: `PHASE4_REPORT.md`, `RELEASE_READINESS.md`, `CHANGELOG.md`, `INSTALL_AND_ROLLBACK.md`, `THIRD_PARTY_NOTICES.md`, `RUNTIME_VALIDATION.md`, `README.md`.
- Maschinenlesbares Manifest: `/run/media/ameliek/RuFS/mc/clients/prism-instances/mcpreflight-phase4-artifacts/PHASE4_VALIDATION_MANIFEST.json`
- Qualifizierte lokale Patch-Artefakte: `/run/media/ameliek/RuFS/mc/clients/prism-instances/mcpreflight-phase4-artifacts/patches/`
- Synthetisches Runtime-Fixture: `/run/media/ameliek/RuFS/mc/clients/prism-instances/mcpreflight-phase4-artifacts/mcpreflight-runtime-fixture.jar` (`26d2de03c6c0e3f5d314cb99f7453cdbac64c87455bc18a2e483759cf87b82be`)
- Persistierte Sandbox-Run-Reports: `~/.local/state/mcpreflight/validation/{run-aAAO48,run-7Em665,run-l8jG9t,run-G7AsAd}/report.json`
