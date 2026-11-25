# mcpreflight 0.1.0 — Independent Engineering Review & Release Readiness

Datum: 2026-11-25  
Geprüfter Stand: `/home/ameliek/repos/mcpreflight` (`mcpreflight 0.1.0`, `~/.local/bin/mcpreflight`)

## Gesamturteil

**NO-GO für finales Release `0.1.0` (Patch-Qualifikation & Phase-4-Abschluss ausstehend).**  
**CONDITIONAL GO für `0.1.0-rc1` als reine Static-Preflight-, Repair-Plan-/Build- und qualifizierte Sandbox-CLI.**

Alle während des unabhängigen Engineering-Reviews identifizierten Implementierungsfehler (5 bestätigte Defekte inkl. Patch-TOCTOU, Fixture-Regressions-Gate, `userns`/IPv6-Realprüfung, Signal-Weiterleitung in `launch.sh`, `doctor`-Komponentenprüfung und Doku-Abweichungen) wurden behoben und durch sämtliche Regressionstests verifiziert. Die Freigabe von `0.1.0` als vollständig qualifiziertes Phase-4-Release ist jedoch weiterhin durch die noch ausstehende, explizit freizugebende dynamische Minecraft-Runtime-Validierung blockiert.

---

## 1. Review-Ergebnisse nach Prüfbereich

| # | Prüfbereich | Bewertung | Befunde & behobene Fehler |
| --- | --- | --- | --- |
| 1 | **Sandbox-Escape & Host-Freigaben** | **PASS (nach Fix)** | Bubblewrap 0.13.1 nutzt `--unshare-all --unshare-user --disable-userns --cap-drop ALL --die-with-parent --new-session --clearenv --remount-ro /`. `/root`, `/etc/passwd`, `/run/user`, `/run/dbus`, `/tmp/.X11-unix`, `/dev/dri`, `/dev/nvidia0` fehlen; `/home` ist leer. Guest-Export- und Fixture-Pfade werden via `canonicalize()` + `starts_with(&work)` sowie `symlink_metadata()` gegen Symlink-Escapes abgesichert. |
| 2 | **Tatsächliche Isolation statt Flag-Prüfung** | **PASS (nach Fix)** | **Behoben (BUG-3)**: `sandbox::probe()` prüft nun zusätzlich real im Kernel, dass verschachteltes `/usr/bin/unshare -U true` fehlschlägt (`userns_disabled: true`), `/proc/net/ipv6_route` keine externen Routen führt, sensitive Host-Env-Variablen (`AWS_SECRET_ACCESS_KEY`, `GITHUB_TOKEN`, `WAYLAND_DISPLAY`, `DISPLAY`, `DBUS_SESSION_BUS_ADDRESS`, `XAUTHORITY`, Sentinel) abwesend sind und privates `Xvfb` + Mesa `llvmpipe` (`Accelerated: no`, `__GLX_VENDOR_LIBRARY_NAME=mesa`, `__EGL_VENDOR_LIBRARY_FILENAMES=50_mesa.json`) tatsächlich startet. |
| 3 | **Reproduzierbarkeit & Cache-Korrektheit** | **PASS (nach Fix)** | **Behoben (BUG-4)**: `Components::locate()` / `artifacts()` prüfen und hashen nun auch `.components/repair/AerialHellInvokerPatch.class`. Deterministische ZIP- und JSONL-Gzip-Ausgaben (`mtime=0`) bestehen die Akzeptanztests. *Bekannte Einschränkung*: `static_fixture()` schreibt wegen zufälliger `run-*`-Pfade nicht wiederverwendbare Staging-Cache-Dateien unter `~/.cache/mcpreflight/` (kein Korrektheitsfehler, aber Cache-Wachstum bei vielen Läufen). |
| 4 | **TOCTOU bei hashgebundenen Patch-Artefakten** | **PASS (nach Fix)** | **Behoben (BUG-1)**: `crates/validation/src/lib.rs::patch_copy()` verifizierte zuvor das externe Patch-Verzeichnis und las danach `manifest.json` sowie `patched.jar` erneut (TOCTOU-Fenster). Jetzt werden `manifest.json` und `patched.jar` zuerst in ein privates `0700`-Unterverzeichnis des Runs (`root/patch-{index}/`) kopiert und erst dort via `mcpreflight_repair::verify()` geprüft; Quell- und Patch-Hash werden gegen die verifizierte Rückgabe abgeglichen. `fixture::copy()` kopierte bereits vor dem Hash-Abgleich. |
| 5 | **JVM-Verifikation & effektive Mixin-Transformationen** | **BLOCKED (Runtime ausstehend)** | Statische Pipeline kennzeichnet `MIXIN_TRANSFORMATIONS_UNVERIFIED` ehrlich als `UNKNOWN`. Runtime-Adapter setzt `-Xverify:all`, `-Dmixin.debug.export=true` und untersucht exportierte `Mob.class` per `javap -p -s` in einer zweiten Sandbox. **Behoben (BUG-2)**: Das symbolische Regressions-Gate (`new == 0`) gilt nun auch bei gesetztem `--fixture` (exkludiert ausschließlich `mcpreflight_runtime_fixture`, nicht Patch-Regressionen). **Offen**: Kein realer Minecraft-26.3-Lauf mangels Runtime-Freigabe. |
| 6 | **Semantische Korrektheit des Aerial-Hell-Invokers** | **PASS (statisch) / OPEN (dynamisch)** | `javap -v` verifiziert: `MobSunBurnInvoker.class` (Major 69 / Java 25) trägt `@Mixin(Mob.class)` in `RuntimeInvisibleAnnotations` (`RetentionPolicy.CLASS`) und `@Invoker("isSunBurnTick")` in `RuntimeVisibleAnnotations` (`RetentionPolicy.RUNTIME`). `ShadowTrollEntity.aiStep()V` ersetzt exakt 1 Aufrufstelle (`INVOKEVIRTUAL` → `CHECKCAST` + `INVOKEINTERFACE`), `StackMapTable` ist gültig (`same_frame_extended`, `offset_delta = 67` → `67: return`). `aerialhell.classtweaker` enthält `0` Vorkommen von `isSunBurnTick`; `aerialhell.mixins.json` registriert `MobSunBurnInvoker`. Graveyard bleibt bytegleich. Dynamische Prüfung (Mixin-Export + Tag/Nacht/Schatten-Dispatch) steht aus. |
| 7 | **Prozessbereinigung bei Crash, Timeout, Abbruch** | **PASS (nach Fix)** | **Behoben (BUG-5)**: `launch.sh` startet `"$@"` nun im Hintergrund mit explizitem Signal-Forwarding (`trap 'kill "$child" "$display" ...' HUP INT TERM`), bewahrt den exakten Exit-Code und beendet `Xvfb` deterministisch bei normalem Ende, Crash und Signal. Kombiniert mit `timeout --kill-after=5s --signal=TERM`, `--unshare-pid` und `--die-with-parent` bestätigt der Watchdog-Test Exit `124` ohne überlebende Kindprozesse (`descendant_sentinel_absent: true`). |
| 8 | **Taxonomie (`CONFIRMED`, `CONDITIONAL`, `UNKNOWN`, `VALIDATED`)** | **PASS** | `FINAL_METHOD_OVERRIDE` wird nur mit exakter Crash-Korrelation `CONFIRMED`, sonst `CONDITIONAL`. Optionale Entrypoints (`emi`) sind `CONDITIONAL` (`start_blocker: false`). Nicht ausgeführte Mixins/offene Supertypen sind `UNKNOWN`. Kein Lauf vergibt `VALIDATED` oder `QUALIFIED` ohne explizite Prüfung; Fixture-Ergebnisse sind als `FIXTURE_SELF_REPORT_OBSERVED` (untrusted) markiert. `graphics_observations` sind getrennt von `jvm_verification.observed_errors`. |
| 9 | **Keine Veränderungen der Produktionsinstanz** | **PASS** | Alle 3.023 Dateien in `/run/media/ameliek/RuFS/mc/clients/prism-instances/CCTestgrounds/minecraft` behielten über sämtliche Tests hinweg identische SHA-256-Hashes (`changed_files: []`). Zielpfade innerhalb von Prism/Minecraft werden sowohl bei `repair build` als auch bei `validate run` abgelehnt. |
| 10 | **Installierbarkeit & Dokumentation** | **PASS (nach Fix)** | **Behoben (BUG-5/Doku)**: `./install.sh` baut sämtliche Komponenten (InterMed, FabricSnapshot, Uika-Overlay, `AerialHellInvokerPatch`, Release-CLI), verifiziert den Symlink `~/.local/bin/mcpreflight` und besteht `mcpreflight doctor`. `README.md` und `RUNTIME_VALIDATION.md` wurden an `--allow-local-adaptation`, mehrfaches `--patch`, `--timeout-seconds` und die gehärtete Xvfb/Mesa-Probe angepasst. |

---

## 2. Konkrete Freigabeblocker für `0.1.0`

1. **BL-1 (Kritisch — Dynamische Runtime-Qualifikation nicht durchgeführt)**:
   - Minecraft 26.3, die Ziel-Mods und das synthetische Runtime-Fixture (`mcpreflight-runtime-fixture.jar`, SHA-256 `0740aea0d54735917d4c2165d36a0e74551d4c78606abbcbe1748d62cc3c909e`) wurden wegen fehlender `--approve-runtime`-Freigabe noch nicht in der Sandbox ausgeführt.
   - **Erforderlich zum Schließen**: Explizite Freigabe der gebündelten Sandbox-Läufe (Minimal-Instanz + vollständiges CCTestgrounds), Nachweis von `Mob.class` (`vanilla_is_private: true`, `invoker_present: true`), `0` JVM-Linkage-/Verifier-/Mixin-Fehlern unter `-Xverify:all`, bestandenem Tag/Nacht/Schatten- und Glider-Fixture sowie konsolidiertem `PHASE4_REPORT.md`.
2. **BL-2 (Mittel — Kein Git-Release-Commit / Tag)**:
   - Das Repository `/home/ameliek/repos/mcpreflight` hat derzeit 0 Commits (`main` ohne Commit-Historie).
   - **Erforderlich zum Schließen**: Initialen Review-/Release-Commit erstellen und nach Abschluss von BL-1 als `v0.1.0` taggen.

## 3. Dokumentierte, nicht-blockierende Einschränkungen

- **Ressourcenlimits**: Per-Prozess-/Per-UID-`prlimit` + Watchdog; kein delegiertes cgroup-v2-Aggregatlimit für Gesamt-RAM oder Plattenquota. Gemeinsamer Host-Kernel.
- **Reliable Gliders & EMI**: EMI für Minecraft 26.3 Fabric ist in CCTestgrounds nicht installiert (stattdessen JEI `jei-26.3-fabric-31.23.0.130.jar`). `reliable-gliders-emi-mitigation` ist ausdrücklich eine `MITIGATION`, kein voller EMI-Anvil-`FIX`.
- **StrawberryLib / DataSync**: Bleibt strikt `PLAN_ONLY` (unverändert gesperrt, keine Auth-Fixtures oder echten Zugangsdaten).
- **Aerial Hell Lizenz**: `aerialhell-graveyard-invoker` ist strikt `LOCAL_NON_REDISTRIBUTABLE_ONLY` (CC BY-NC-SA 4.0) und erfordert explizit `--allow-local-adaptation`.

## 4. Verifizierte Nachweise (Stand nach Review-Fixes)

- `./install.sh` + `mcpreflight doctor`: **PASS**
- `cargo test --locked --offline`: **PASS** (2/2 Tests inkl. `sandbox_probe_enforces_isolation_and_xvfb_mesa`)
- `python3 tests/acceptance.py /run/media/ameliek/RuFS/mc/clients/prism-instances/CCTestgrounds/minecraft`: **PASS**
- `python3 tests/repair_acceptance.py /run/media/ameliek/RuFS/mc/clients/prism-instances/CCTestgrounds/minecraft <tmp>`: **PASS** (`3023` Produktionsdateien unverändert)
- `python3 tests/validation_acceptance.py /run/media/ameliek/RuFS/mc/clients/prism-instances/CCTestgrounds/minecraft /run/media/ameliek/RuFS/mc/clients/prism-instances/mcpreflight-phase4-artifacts/patches <tmp>`: **PASS** (`3023` Produktionsdateien unverändert)
