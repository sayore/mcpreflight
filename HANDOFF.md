# mcpreflight — Handoff & Recovery Status

Zuletzt aktualisiert: 2026-11-25 (nach unabhängigem Engineering Review von 0.1.0)

## 1. Aktueller Implementierungsstand

- **Repository**: `/home/ameliek/repos/mcpreflight` (noch ohne Git-Commits)
- **Installierte CLI**: `~/.local/bin/mcpreflight` -> `/home/ameliek/repos/mcpreflight/target/release/mcpreflight` (frisch gebaut via `./install.sh`)
- **Komponenten (`mcpreflight doctor`)**:
  - InterMed `7d90f2e557a2eb6fe954fad51d8454da913c5252`
  - Fabric Loader `0.20.1`
  - Uika `96742806d7d9855e8281422be7b5d85ff3d4e7d9`
  - `.components/repair/AerialHellInvokerPatch.class` (nun ebenfalls durch `Components::locate()`/`doctor` geprüft)
- **Im Engineering Review behobene Defekte**:
  1. **TOCTOU eliminiert (`crates/validation/src/lib.rs::patch_copy`)**: `manifest.json` und `patched.jar` werden vor `mcpreflight_repair::verify()` in ein privates `0700`-Run-Verzeichnis (`root/patch-{index}/`) kopiert und erst dort verifiziert.
  2. **Symbolisches Regressions-Gate korrigiert (`crates/validation/src/lib.rs`)**: `symbolic_evidence()` filtert nur `mcpreflight_runtime_fixture`, sodass `new == 0` auch bei gesetztem `--fixture` für alle Patches erzwungen wird.
  3. **Reale Sandbox-Durchsetzung erweitert (`crates/validation/src/sandbox.rs`)**: `probe()` prüft nun real, dass `/usr/bin/unshare -U true` im Kernel fehlschlägt (`userns_disabled: true`), IPv6 keine externen Routen hat, sensitive Env-Vars gelöscht sind und privates `Xvfb` + Mesa `llvmpipe` (`Accelerated: no`) läuft.
  4. **Signal-Weiterleitung & Prozessbereinigung (`crates/validation/src/launch.sh`)**: Explizites `kill "$child" "$display"` bei `HUP`/`INT`/`TERM` mit Erhalt des Child-Exit-Codes.
  5. **Komponentenprüfung & Doku (`crates/orchestration/src/lib.rs`, `README.md`, `RUNTIME_VALIDATION.md`)**: `doctor` prüft `AerialHellInvokerPatch.class`; Doku an `--allow-local-adaptation`, mehrfaches `--patch` und `--timeout-seconds` angepasst.
- **Release-Readiness-Bewertung**: Siehe `RELEASE_READINESS.md` (**NO-GO für finales 0.1.0-Release**, **CONDITIONAL GO für 0.1.0-rc1 CLI**).

## 2. Offene Aufgaben / Release-Blocker

1. **BL-1**: Explizite Runtime-Freigabe (`--approve-runtime`) für die isolierten Bubblewrap-Sandbox-Läufe (Minimal-Instanz + vollständiges CCTestgrounds mit beiden Patches + `mcpreflight-runtime-fixture.jar`) einholen und ausführen, danach konsolidierten `PHASE4_REPORT.md` erstellen.
2. **BL-2**: Initialen Git-Commit / Release-Tag (`v0.1.0-rc1` / `v0.1.0`) erstellen.

## 3. Letzte erfolgreiche Tests

- `./install.sh` + `mcpreflight doctor`: **PASS**
- `cargo test --locked --offline`: **PASS** (2/2 Tests)
- `javap -v -p -c` auf `MobSunBurnInvoker.class` und gepatchter `ShadowTrollEntity.class`: **PASS** (Major 69, korrekte Annotation-Retentions, gültige `StackMapTable` `offset_delta = 67`)
- `python3 tests/acceptance.py /run/media/ameliek/RuFS/mc/clients/prism-instances/CCTestgrounds/minecraft`: **PASS**
- `python3 tests/repair_acceptance.py /run/media/ameliek/RuFS/mc/clients/prism-instances/CCTestgrounds/minecraft <tmp>`: **PASS** (`3023` Produktionsdateien unverändert)
- `python3 tests/validation_acceptance.py /run/media/ameliek/RuFS/mc/clients/prism-instances/CCTestgrounds/minecraft /run/media/ameliek/RuFS/mc/clients/prism-instances/mcpreflight-phase4-artifacts/patches <tmp>`: **PASS** (`3023` Produktionsdateien unverändert)

## 4. Artefaktpfade

- Release-Readiness-Bericht: `/home/ameliek/repos/mcpreflight/RELEASE_READINESS.md`
- Zielinstanz (read-only, unverändert): `/run/media/ameliek/RuFS/mc/clients/prism-instances/CCTestgrounds/minecraft`
- Phase-4-Artefakte: `/run/media/ameliek/RuFS/mc/clients/prism-instances/mcpreflight-phase4-artifacts/`
  - `patches/aerialhell-graveyard-invoker/` (`patched_sha256`: `f7b5cdb04188c35820328a312a982532ff5baae54da3afefc97380e2b85b07dd`)
  - `patches/reliable-gliders-emi-mitigation/` (`patched_sha256`: `a4b7dd7a7d7df43111d054c0437fb2aca48b4c684d2e1991dafc0227299bc864`)
  - `mcpreflight-runtime-fixture.jar` (`0740aea0d54735917d4c2165d36a0e74551d4c78606abbcbe1748d62cc3c909e`)

## 5. Nächster konkreter Arbeitsschritt

Auf explizite Runtime-Freigabe für die beiden isolierten Sandbox-Minecraft-Läufe (BL-1) warten und nach erfolgreichem Abschluss `PHASE4_REPORT.md` sowie den Release-Commit/Tag (BL-2) erstellen.
