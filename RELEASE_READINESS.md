# mcpreflight 0.1.0 — Release Readiness & Gate Decision

Datum: 2026-11-25  
Release-Tag: **`v0.1.0`**

## Gate-Entscheidung

**GO für lokales Release `v0.1.0`.**

Alle definierten Release-Kriterien aus Engineering Review und Phase-4-Runtime-Qualifikation sind erfüllt:

1. **Sandbox-Qualifikation**: Bubblewrap 0.13.1 mit Network-, PID-, Mount- und User-Namespace-Isolation, `--disable-userns` real im Kernel verifiziert, `external_routes: 0` (IPv4/IPv6), Host-Credentials/Display/DBus/GPU verborgen, Env-Scrubbing verifiziert, privates `Xvfb` + Mesa `llvmpipe` + SDL3 X11 EGL funktional, Watchdog & Prozessbereinigung verifiziert.
2. **Engineering-Review-Fixes**: Patch-TOCTOU eliminiert, symbolisches Regressions-Gate auch bei gesetztem `--fixture` aktiv, `doctor` prüft alle 3 ASM-Repair-Adapter, `launch.sh` mit Signal-Forwarding.
3. **Alle 4 disjunkten CCTestgrounds-Reparaturartefakte qualifiziert**:
   - `aerialhell-graveyard-invoker` (CC BY-NC-SA 4.0, lokal): `Mob.class` `vanilla_is_private: true` + `invoker_present: true`, 4/4 Behavior-Fixtures `PASS`.
   - `graveyard-smoldering-light-guard` (GPL-3.0-only, lokal, BL-3): `SmolderingWood(true/false)` & `HerringbonePlankBlock` Licht, Platzierung, Zustandswechsel & Save/Reload `PASS`.
   - `reliable-gliders-emi-mitigation` (MIT, `MITIGATION`): `emi_reload`, `conventional_crafting`, `gliding` `PASS`.
   - `sophisticatedbackpacks-fluid-config-guard` (GPL-3.0, lokal, BL-4): Pre-World-Rezeptladen & Welterstellung mit `RebornCore` `PASS`.
   - `datasync`: bleibt strikt `PLAN_ONLY` (keine Auth-Anfragen, keine modifizierten Bytes).
4. **Vollständiges 143-Mod-CCTestgrounds end-to-end validiert (`run-8yBfZp`)**:
   - 0 Mods entfernt, 9/9 anwendbare Fixture-Fälle `PASS` (inkl. `world.save_and_reload`), 0 JVM-Linkage-/Verifier-/Mixin-Fehler unter `-Xverify:all`, 0 Sandbox-Grafikfehler.
5. **Produktionsintegrität & Regressionstests**:
   - `./install.sh`, `mcpreflight doctor`, `cargo test --locked --offline` (3/3), `tests/acceptance.py`, `tests/repair_acceptance.py`, `tests/validation_acceptance.py` alle **PASS**.
   - Alle 3.023 Produktionsdateien in `CCTestgrounds/minecraft` hash-identisch (`changed_files: []`).

## Dokumentierte, nicht-blockierende Einschränkungen

- Per-Prozess-/Per-UID-`prlimit` + Watchdog (kein delegiertes cgroup-v2-Aggregatlimit; gemeinsamer Host-Kernel).
- `reliable-gliders-emi-mitigation` ist eine `MITIGATION` und stellt die historische EMI-Anvil-Anzeige nicht wieder her.
- `datasync` (`METHOD_DESCRIPTOR_MISMATCH`) bleibt `PLAN_ONLY`.
- Die 3 Bytecode-Reparaturartefakte (`aerialhell-graveyard-invoker`, `graveyard-smoldering-light-guard`, `sophisticatedbackpacks-fluid-config-guard`) sind strikt `LOCAL_NON_REDISTRIBUTABLE_ONLY` (`--allow-local-adaptation`).
- Bei vollständigem 143-Mod-Shutdown meldet Minecrafts `ClientShutdownWatchdog` nach `Minecraft.stop()` einen nicht-daemonisierten Mod-Worker-Thread (`Client shutdown from post-main`); alle Weltdaten werden zuvor sauber gespeichert.
