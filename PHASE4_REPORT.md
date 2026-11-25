# mcpreflight — Phase 4 Consolidated Runtime Qualification Report

Datum: 2026-11-25  
Zielinstanz (read-only): `/run/media/ameliek/RuFS/mc/clients/prism-instances/CCTestgrounds/minecraft`  
Minecraft / Loader: `26.3` / `Fabric Loader 0.20.1` / `Temurin Java 25.0.4.1`

## Zusammenfassung

| Ziel / Fall | Statische Evidenz | Dynamische Evidenz (Sandbox) | Ergebnis |
| --- | --- | --- | --- |
| **Bubblewrap-Sandbox & Xvfb/Mesa** | `validate probe` + Unit-Tests | `llvmpipe`, `Accelerated: no`, `userns_disabled: true`, `external_routes: 0`, SDL3 X11 EGL funktional | **QUALIFIZIERT** |
| **Aerial Hell 0.7.9 × Graveyard 4.0.0** (`aerialhell-graveyard-invoker`) | `STATIC_INVOKER_PATCH_VERIFIED` (`FINAL_METHOD_OVERRIDE` beseitigt, `0` neue symbolische Evidenz) | Original-Crash reproduziert (`run-aAAO48`); gepatcht (`run-7Em665`, `run-l8jG9t`): `Mob.class`-Export beweist `private isSunBurnTick()` + `public mcpreflight$invokeVanillaSunBurnTick()`, `0` JVM-Fehler unter `-Xverify:all`, 4/4 Behavior-Fixtures `PASS` | **QUALIFIZIERT** (lokale Anpassung, CC BY-NC-SA 4.0, non-redistributable) |
| **Reliable Gliders 2.1.1+26.3** (`reliable-gliders-emi-mitigation`) | `STATIC_METADATA_MITIGATION_VERIFIED` (toter `emi`-Entrypoint entfernt, 33 Classfiles bytegleich) | `run-7Em665`: `conventional_crafting` `PASS`, `gliding` `PASS`; `emi_reload`/`emi_anvil` `SKIP` (EMI nicht in CCTestgrounds installiert; JEI im Einsatz) | **QUALIFIZIERT ALS MITIGATION** (kein voller EMI-Anvil-Fix) |
| **StrawberryLib / DataSync** | `METHOD_DESCRIPTOR_MISMATCH` statisch belegt (`Services.sessionService` → `SessionService`) | Kein Lauf, kein Patch-Build, keine Auth-Anfragen | **`PLAN_ONLY`** (unverändert gesperrt) |
| **Vollständiges CCTestgrounds (143 Mods)** | Nach beiden Patches `0` statische Startblocker | `run-l8jG9t` + isolierte Reproduktion `run-G7AsAd`: neuer Runtime-Startblocker **PFM 1.5.1 × Graveyard 4.0.0** (`SmolderingWood.light` → `IllegalArgumentException`) | **BLOCKIERT** (verbleibt auf RC-Stand `v0.1.0-rc1`) |

---

## 1. Sandbox-Qualifikation

Verifiziert per `mcpreflight validate probe`, `cargo test --locked --offline` und `tests/validation_acceptance.py`:

- **Namespaces & Capabilities**: Getrennte Network-, PID- und Mount-Namespaces; `CapEff: 0`; verschachteltes `/usr/bin/unshare -U true` vom Kernel blockiert (`userns_disabled: true`).
- **Netzwerk**: `external_routes: 0` (IPv4 + IPv6); in realen Läufen schlägt `discovery.minecraftservices.com` sofort mit `UnknownHostException` fehl.
- **Host-Isolation**: `/root`, `/etc/passwd`, `/run/user`, `/run/dbus`, `/tmp/.X11-unix`, `/dev/dri`, `/dev/nvidia0` abwesend; sensitive Env-Variablen (`AWS_SECRET_ACCESS_KEY`, `GITHUB_TOKEN`, `WAYLAND_DISPLAY`, `DISPLAY`, `DBUS_SESSION_BUS_ADDRESS`, `XAUTHORITY`, Sentinel) gelöscht.
- **Grafikprofil (`launch.sh`)**: Privates `Xvfb :91` + Mesa `llvmpipe (LLVM 23.1.5, 256 bits)` (`Accelerated: no`, `__GLX_VENDOR_LIBRARY_NAME=mesa`, `__EGL_VENDOR_LIBRARY_FILENAMES=50_mesa.json`, `SDL_VIDEO_DRIVER=x11`, `SDL_VIDEO_FORCE_EGL=1`, privates `XDG_RUNTIME_DIR=/run`). Minecraft 26.3 RenderPearl/SDL3 erstellt das OpenGL-4.6-Software-Fenster fehlerfrei (`sandbox_graphics_markers: []`).
- **Limits & Bereinigung**: Watchdog-Timeout liefert Exit `124` ohne überlebende Kindprozesse (`descendant_sentinel_absent: true`); `launch.sh` leitet `HUP`/`INT`/`TERM` an Child + `Xvfb` weiter.

---

## 2. Statische vs. Dynamische Evidenz der Reparaturfälle

### 2.1 Aerial Hell 0.7.9 × Graveyard 4.0.0 (`aerialhell-graveyard-invoker`)

- **Statische Evidenz**:
  - Quelle: `aerialhell-0.7.9_fabric26.3.jar` (`SHA-256`: `e88d331981e3700e1f7b1acbc1a91b0d60f2c0a4bfced6c4a2652539b9daf8f1`, unsigniert, CC BY-NC-SA 4.0).
  - Patch-Artefakt: `patched.jar` (`SHA-256`: `f7b5cdb04188c35820328a312a982532ff5baae54da3afefc97380e2b85b07dd`, `LOCAL_NON_REDISTRIBUTABLE_ONLY`).
  - Exaktes Delta: `aerialhell.classtweaker` entfernt ausschließlich `accessible method net/minecraft/world/entity/Mob isSunBurnTick ()Z`; `aerialhell.mixins.json` registriert `MobSunBurnInvoker`; `fr/factionbedrock/aerialhell/Mixin/MobSunBurnInvoker.class` (`e57b4ea95a084935a1260af5f66aec180f402c6696679e3764a1f4d37ded77e4`, Major 69) hinzugefügt; ausschließlich `ShadowTrollEntity.aiStep()V` umgeschrieben (`INVOKEVIRTUAL` → `CHECKCAST` + `INVOKEINTERFACE`, gültige `StackMapTable` `offset_delta = 67`); 788 weitere Klassen und Graveyard komplett unverändert.
- **Dynamische Evidenz**:
  - **Reproduktion (`run-aAAO48`, ungepatchte Minimalinstanz, Exit 1)**: Bestätigt `java.lang.IncompatibleClassChangeError: class com.lion.graveyard.entities.HostileGraveyardEntity overrides final method net.minecraft.world.entity.Mob.isSunBurnTick()Z`.
  - **Qualifikation (`run-7Em665`, gepatchte Minimalinstanz + Fixture `26d2de03c6c0e3f5d314cb99f7453cdbac64c87455bc18a2e483759cf87b82be`)**:
    - Mixin-Export `net/minecraft/world/entity/Mob.class` (`javap -p -s`, Exit 0):
      - `vanilla_method`: `private boolean isSunBurnTick();` (`vanilla_is_private: true`)
      - `review_invoker`: `public boolean mcpreflight$invokeVanillaSunBurnTick();` (`invoker_present: true`)
    - `-Xverify:all`: `0` Linkage-, Verifier- oder Mixin-Fehler.
    - Fixture-Beobachtungen (synthetische Flat-Welt, mehrtickige Licht-Engine-Auswertung):
      - `aerialhell.graveyard.mixin_bridge`: **PASS** (`vanillaPrivate=true`, `implementsInvoker=true`, `bridgePublic=true`, `gyProtected=true`)
      - `aerialhell.graveyard.entity_registration`: **PASS** (`shadow_troll`, `ghoul`, `revenant`, `skeleton_creeper`)
      - `aerialhell.shadow_troll.day_night_shade`: **PASS** (Sonnenlicht `true` + `isDisappearing()=true`, Schatten `false`, Nacht `false`)
      - `graveyard.hostile_entity.day_night_shade`: **PASS** (Sonnenlicht `true`, Schatten `false`, Nacht `false`)

### 2.2 Reliable Gliders 2.1.1+26.3 (`reliable-gliders-emi-mitigation`)

- **Klassifikation**: Ausdrücklich **`MITIGATION`**, kein vollständiger EMI-Anvil-`FIX`.
- **Statische Evidenz**: `patched.jar` (`SHA-256`: `a4b7dd7a7d7df43111d054c0437fb2aca48b4c684d2e1991dafc0227299bc864`, MIT-Lizenz erhalten) entfernt ausschließlich `/entrypoints/emi` aus `fabric.mod.json`; alle 33 Classfiles sind bytegleich; `0` neue symbolische Evidenz.
- **EMI-Bewertung**: EMI für Minecraft 26.3 Fabric ist in CCTestgrounds **nicht installiert** (stattdessen `jei-26.3-fabric-31.23.0.130.jar`). Der historische Upstream-EMI-Anvil-Plugin-Code wurde upstream per Stonecutter für `<26.1` ausgeklammert; eine vollständige Wiederherstellung erfordert eine 26.3-kompatible EMI-Version und ein separates EMI-Addon/PR.
- **Dynamische Evidenz (`run-7Em665`)**:
  - `reliable_gliders.conventional_crafting`: **PASS** (`reliable_gliders:glider` und `reliable_gliders:glider_dye` im `RecipeManager` geladen).
  - `reliable_gliders.gliding`: **PASS** (`GliderItem` vorhanden, `GlidingState.getGliderStack` / `receiveClientState` / `isGliding` / Landung sauber verifiziert).
  - `reliable_gliders.emi_reload` & `reliable_gliders.emi_anvil`: **SKIP** (EMI nicht installiert; `getEntrypointContainers("emi", ...)` meldet `reliable_gliders_declared=false`).

### 2.3 StrawberryLib / DataSync (`METHOD_DESCRIPTOR_MISMATCH`)

- Bleibt strikt **`PLAN_ONLY`**. Build ist unbedingt gesperrt; keine modifizierten Bytes, keine Auth-Fixtures, keine realen Authentifizierungsanfragen.

---

## 3. Neu entdeckter Runtime-Konflikt im vollständigen CCTestgrounds (143 Mods)

- **Lauf (`run-l8jG9t`)**: Alle 143 Mods + beide Patches + Fixture in der Bubblewrap-Sandbox.
  - Aerial Hell × Graveyard bestand vollständig (`Mob.class`: `vanilla_is_private: true`, `invoker_present: true`; `0` JVM-Linkage-/Verifier-/Mixin-Fehler).
  - `client`-Entrypoint stürzte in **Paladin's Furniture Mod (`pfm` 1.5.1, `LGPL-3.0-only`)** beim dynamischen Kopieren von **Graveyard (`4.0.0+mc26.3`, `GPL-3.0-only`)** `SmolderingWood` ab:
    ```
    java.lang.RuntimeException: Could not execute entrypoint stage 'client' due to errors, provided by 'pfm' at 'com.unlikepaladin.pfm.client.fabric.PaladinFurnitureModClientFabric'!
    Caused by: java.lang.IllegalArgumentException: Cannot get property BooleanProperty{name=smoldering, clazz=class java.lang.Boolean, values=[true, false]} as it does not exist in Block{[unregistered]}
      at com.lion.graveyard.blocks.SmolderingWood.light(SmolderingWood.java:41)
      at com.unlikepaladin.pfm.blocks.HerringbonePlankBlock.<init>(HerringbonePlankBlock.java:25)
    ```
- **Isolierte Reproduktion (`run-G7AsAd`, 5 Mods: Fabric API, GeckoLib, Graveyard, VillagerTradingPlus, PFM)**: Exakt reproduziert (`dynamic.state: "RUNTIME_CRASH_OBSERVED"`, Exit 1).
- **Ursache**: `SmolderingWood.light(BlockState)` ruft `state.getValue(SMOLDERING)` ohne `state.hasProperty(SMOLDERING)`-Guard auf; PFM kopiert `BlockBehaviour.Properties` von `SmolderingWood` auf `HerringbonePlankBlock` ohne `smoldering`-Property.
- **Konsequenz**: Keine blinde Bytecode-Änderung und keine Deaktivierung von Mods. `crates/validation` klassifiziert Entrypoint-Crashes nun explizit als `RUNTIME_CRASH_OBSERVED` (Exit 1, abgesichert durch neuen Unit-Test).

---

## 4. Integrität der produktiven Instanz

Alle Dateien in `/run/media/ameliek/RuFS/mc/clients/prism-instances/CCTestgrounds/minecraft` blieben während sämtlicher Läufe und Regressionstests nachweislich unverändert (`unchanged: true`, `changed: []`).
