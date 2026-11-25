# mcpreflight — Handoff & Release Status (`v0.1.0`)

Zuletzt aktualisiert: 2026-11-25

## 1. Release-Stand

- **Version / Tag**: `v0.1.0` (lokaler Git-Tag auf `main`, kein externer Push).
- **Installierte CLI**: `~/.local/bin/mcpreflight` -> `/home/ameliek/repos/mcpreflight/target/release/mcpreflight`.
- **Komponenten (`mcpreflight doctor`)**: InterMed, Fabric Loader 0.20.1, Uika, `AerialHellInvokerPatch`, `GraveyardSmolderingLightPatch`, `SophisticatedFluidConfigPatch`.
- **Phase-4-Abschluss**: **VOLLSTÄNDIG QUALIFIZIERT (`run-8yBfZp`)** — alle 143 Mods von CCTestgrounds mit 4 disjunkten lokalen Patch-Artefakten, 0 entfernten Mods, 9/9 anwendbaren Verhaltens-/Save-/Reload-Cases `PASS`, 0 JVM-Linkage-/Verifier-/Mixin-Fehlern unter `-Xverify:all` und 3.023 unveränderten Produktionsdateien.

## 2. Qualifizierte Artefakte

- `aerialhell-graveyard-invoker` (`f7b5cdb04188c35820328a312a982532ff5baae54da3afefc97380e2b85b07dd`, CC BY-NC-SA 4.0, lokal)
- `graveyard-smoldering-light-guard` (`5d296b5dcdc005270eb062d2359138af3995c3db72e94e63327e258c3d7b83d5`, GPL-3.0-only, lokal)
- `reliable-gliders-emi-mitigation` (`a4b7dd7a7d7df43111d054c0437fb2aca48b4c684d2e1991dafc0227299bc864`, MIT, `MITIGATION`)
- `sophisticatedbackpacks-fluid-config-guard` (`503d16cfa67201c9de9374f0f7dab25b04a2d879c2a2d127e647a84ff947f468`, GPL-3.0, lokal)
- `datasync`: bleibt strikt `PLAN_ONLY`.

## 3. Dokumentation & Artefaktpfade

- Repo-Dokumentation: `README.md`, `RUNTIME_VALIDATION.md`, `PHASE4_REPORT.md`, `RELEASE_READINESS.md`, `CHANGELOG.md`, `INSTALL_AND_ROLLBACK.md`, `THIRD_PARTY_NOTICES.md`.
- Validierungsmanifest: `/run/media/ameliek/RuFS/mc/clients/prism-instances/mcpreflight-phase4-artifacts/PHASE4_VALIDATION_MANIFEST.json`
- Patch-Artefakte: `/run/media/ameliek/RuFS/mc/clients/prism-instances/mcpreflight-phase4-artifacts/patches/`
- Synthetisches Fixture: `/run/media/ameliek/RuFS/mc/clients/prism-instances/mcpreflight-phase4-artifacts/mcpreflight-runtime-fixture.jar` (`78f59e9e7165be58d50c4278ac9a02514f61bb384a68be6ef3c8191ff0daad44`)

## 4. Nächster optionaler Schritt für den Benutzer

Manuelle Anwendung der 4 verifizierten Patch-Artefakte gemäß `INSTALL_AND_ROLLBACK.md` (nach Backup der 4 Original-JARs und mit mindestens 6 GiB JVM-Heap in Prism für die 143 Mods).
