# mcpreflight — Phase 4 Consolidated Runtime Qualification Report

Datum: 2026-11-25  
Release-Tag: `v0.1.0`  
Zielinstanz (read-only): `/run/media/ameliek/RuFS/mc/clients/prism-instances/CCTestgrounds/minecraft`  
Minecraft / Loader: `26.3` / `Fabric Loader 0.20.1` / `Temurin Java 25.0.4.1`

## Gesamtergebnis

Alle 4 disjunkten, hashgebundenen lokalen Reparaturartefakte wurden statisch und dynamisch qualifiziert. **Der vollständige 143-Mod-Bestand von CCTestgrounds (ohne Deaktivierung oder Entfernung eines einzigen Mods) startete in der isolierten Bubblewrap-Sandbox bis zum Hauptmenü, erstellte eine synthetische Testwelt, generierte Chunks, bestand alle 9 anwendbaren Verhaltens-, Licht-, Entity-, Crafting-, Glider- und Save/Reload-Tests und ließ sämtliche 3.023 Produktionsdateien unverändert.**

| Ziel / Fall | Ziel-JAR (disjunkt) | Statische Evidenz | Dynamische Evidenz (Sandbox) | Ergebnis |
| --- | --- | --- | --- | --- |
| **Bubblewrap-Sandbox & Xvfb/Mesa/SDL3** | — | `validate probe` + Unit-Tests | `llvmpipe`, `Accelerated: no`, `userns_disabled: true`, `external_routes: 0`, SDL3 X11 EGL, 6 GiB Heap-Limit | **QUALIFIZIERT** |
| **Aerial Hell × Graveyard** (`aerialhell-graveyard-invoker`) | `aerialhell-0.7.9_fabric26.3.jar` | `STATIC_INVOKER_PATCH_VERIFIED` (`FINAL_METHOD_OVERRIDE` beseitigt, `0` neue symbolische Evidenz) | Repro `run-aAAO48`; Minimal `run-G4JG9Y` & Vollpack `run-8yBfZp`: `Mob.class` `vanilla_is_private: true`, `invoker_present: true`, `0` JVM-Fehler (`-Xverify:all`), 4/4 Fixture-Fälle `PASS` | **QUALIFIZIERT** (CC BY-NC-SA 4.0, lokal) |
| **Graveyard × PFM (BL-3)** (`graveyard-smoldering-light-guard`) | `graveyard-FABRIC-4.0.0+mc26.3.jar` | `STATIC_SMOLDERING_LIGHT_PATCH_VERIFIED` (`SmolderingWood.light` → `getOptionalValue(SMOLDERING).orElse(false) ? 3 : 0`, 365 Klassen unverändert) | Repro `run-G7AsAd`; Minimal `run-G4JG9Y` & Vollpack `run-8yBfZp`: `SMOLDERING=true`→3, `false`→0, `HerringbonePlankBlock`→0, Platzierung, Zustandswechsel & Save/Reload `PASS` | **QUALIFIZIERT** (GPL-3.0-only, lokal) |
| **Reliable Gliders** (`reliable-gliders-emi-mitigation`) | `reliable_gliders-2.1.1+26.3-fabric.jar` | `STATIC_METADATA_MITIGATION_VERIFIED` (toter `/entrypoints/emi` entfernt, 33 Classfiles bytegleich) | Vollpack `run-8yBfZp`: `emi_reload` `PASS` (`EMI loaded=true`, `rgStillDeclared=false`), `conventional_crafting` `PASS`, `gliding` `PASS`, `emi_anvil` `SKIP` | **QUALIFIZIERT ALS MITIGATION** (MIT) |
| **Sophisticated Backpacks × RebornCore (BL-4)** (`sophisticatedbackpacks-fluid-config-guard`) | `sophisticatedbackpacks-3.24.1.3-fabric-26.3.jar` | `STATIC_FLUID_CONFIG_PATCH_VERIFIED` (`if (!Config.SERVER_SPEC.isLoaded()) return null;` in `ModItems.lambda$registerCapabilities$2`, 296 Klassen unverändert) | Repro `run-oAezrK` (`IllegalStateException: Cannot get config value before config is loaded`); Vollpack `run-8yBfZp`: Welterstellung, Rezept- & Datapack-Laden, Save/Reload `PASS` | **QUALIFIZIERT** (GPL-3.0, lokal) |
| **StrawberryLib / DataSync** | `strawberrylib-fabric-26.3-r1.jar` | `METHOD_DESCRIPTOR_MISMATCH` statisch belegt | Kein Lauf, kein Patch-Build, keine Auth-Anfragen | **`PLAN_ONLY`** (gesperrt) |

---

## 1. Patch-Komposition (keine Überschneidungen)

`crates/validation/src/lib.rs` prüft beim Staging explizit, dass keine zwei `--patch`-Argumente dieselbe Quell-JAR adressieren. Alle 4 Patches wirken auf streng disjunkte Zielarchive:

1. `aerialhell-graveyard-invoker` → `aerialhell-0.7.9_fabric26.3.jar` (`e88d331981...` → `f7b5cdb041...`)
2. `graveyard-smoldering-light-guard` → `graveyard-FABRIC-4.0.0+mc26.3.jar` (`9da9acf474...` → `5d296b5dcd...`, berührt ausschließlich `SmolderingWood.class`, `HostileGraveyardEntity.class` bleibt bytegleich)
3. `reliable-gliders-emi-mitigation` → `reliable_gliders-2.1.1+26.3-fabric.jar` (`18959ca600...` → `a4b7dd7a7d...`)
4. `sophisticatedbackpacks-fluid-config-guard` → `sophisticatedbackpacks-3.24.1.3-fabric-26.3.jar` (`d8a1997c46...` → `503d16cfa6...`)

---

## 2. Vollständige 143-Mod-CCTestgrounds-Validierung (`run-8yBfZp`)

- **Fixture**: `mcpreflight-runtime-fixture.jar` (`SHA-256`: `78f59e9e7165be58d50c4278ac9a02514f61bb384a68be6ef3c8191ff0daad44`).
- **Beobachteter Ablauf**:
  - Vollständige Client-Initialisierung (`CLIENT_STARTED`), Ressourcen- & `ModelManager`-Baking aller 143 Mods (6 GiB Sandbox-Heap), `TitleScreen`.
  - Erstellung der synthetischen Flat-Testwelt, Chunk-Generierung über alle 6 Dimensionen, Spieler- & Entity-Initialisierung.
  - Blockplatzierung (`graveyard:scorched_fence_gate` mit `SMOLDERING=false→true` & `SMOLDERING=false`, `pfm:scorched_graveyard_herringbone_planks`), Lichtemissionsprüfung, Speichern (`saveEverything`), Disconnect, erneutes Laden von Disk (`openWorld`), Verifikation aller persistierten Blöcke & Zustände (`world.save_and_reload => PASS`) und kontrolliertes Beenden (`Minecraft.stop()`).
- **Fixture-Ergebnisse (`run-8yBfZp`)**:
  - `aerialhell.graveyard.entity_registration`: **PASS**
  - `aerialhell.graveyard.mixin_bridge`: **PASS**
  - `aerialhell.shadow_troll.day_night_shade`: **PASS**
  - `graveyard.hostile_entity.day_night_shade`: **PASS**
  - `graveyard.pfm.smoldering_wood_light`: **PASS**
  - `reliable_gliders.conventional_crafting`: **PASS**
  - `reliable_gliders.emi_reload`: **PASS** (`EMI loaded=true`, `rgStillDeclared=false`)
  - `reliable_gliders.emi_anvil`: **SKIP** (Metadatenmitigation stellt kein EMI-Anvil-Plugin bereit)
  - `reliable_gliders.gliding`: **PASS**
  - `world.save_and_reload`: **PASS**
- **JVM- & Grafik-Evidenz (`run-8yBfZp`)**:
  - `jvm_verification.observed_errors`: `[]` (`-Xverify:all`)
  - `graphics_observations.sandbox_graphics_markers`: `[]`
  - `mixin_exports.mob`: `vanilla_is_private: true` (`private boolean isSunBurnTick();`), `invoker_present: true` (`public boolean mcpreflight$invokeVanillaSunBurnTick();`).
  - *Hinweis zum Post-Main-Shutdown*: 23 Sekunden nach `Minecraft.stop()` schrieb `ClientShutdownWatchdog` einen Post-Main-Thread-Dump wegen eines nicht-daemonisierten Mod-Worker-Threads; während Initialisierung, Weltbetrieb, Speichern und Reload traten `0` Mod-Crashes auf.

---

## 3. Integrität der produktiven Instanz

Alle **3.023** Dateien in `/run/media/ameliek/RuFS/mc/clients/prism-instances/CCTestgrounds/minecraft` blieben über sämtliche Läufe und Regressionstests nachweislich unverändert (`unchanged: true`, `changed: []`).
