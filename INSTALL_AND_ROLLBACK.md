# Installations- und Rollback-Anleitung für qualifizierte lokale Reparaturen (`v0.1.0`)

> **Wichtiger Hinweis**: `mcpreflight` verändert niemals automatisch die produktive Prism-/Minecraft-Instanz. Alle 4 qualifizierten Patch-Artefakte werden außerhalb der Instanz erzeugt, per SHA-256 verifiziert und wirken auf streng disjunkte Ziel-JARs.

## 1. Qualifizierte lokale Artefakte (alle 4 in `run-8yBfZp` gemeinsam im 143-Mod-CCTestgrounds validiert)

| Patch-ID | Ziel-Mod (Original SHA-256) | Gepatchte JAR SHA-256 | Lizenz & Nutzung |
| --- | --- | --- | --- |
| `aerialhell-graveyard-invoker` | `aerialhell-0.7.9_fabric26.3.jar`<br>`e88d331981e3700e1f7b1acbc1a91b0d60f2c0a4bfced6c4a2652539b9daf8f1` | `f7b5cdb04188c35820328a312a982532ff5baae54da3afefc97380e2b85b07dd` | **CC BY-NC-SA 4.0** — lokale persönliche Anpassung (`LOCAL_NON_REDISTRIBUTABLE_ONLY`) |
| `graveyard-smoldering-light-guard` | `graveyard-FABRIC-4.0.0+mc26.3.jar`<br>`9da9acf4745db3c7ff326190b35cc31a3d947a856a442962c2f376d963f3ee3f` | `5d296b5dcdc005270eb062d2359138af3995c3db72e94e63327e258c3d7b83d5` | **GPL-3.0-only** — lokale persönliche Anpassung (`LOCAL_NON_REDISTRIBUTABLE_ONLY`, `LICENSE` erhalten) |
| `reliable-gliders-emi-mitigation` | `reliable_gliders-2.1.1+26.3-fabric.jar`<br>`18959ca600fa26aaecb6e2db70cba3843070f72c1d19feff23c1e75d3fca2312` | `a4b7dd7a7d7df43111d054c0437fb2aca48b4c684d2e1991dafc0227299bc864` | **MIT** — Metadaten-`MITIGATION` (`LICENSE_Reliable Gliders` erhalten; kein EMI-Anvil-Fix) |
| `sophisticatedbackpacks-fluid-config-guard` | `sophisticatedbackpacks-3.24.1.3-fabric-26.3.jar`<br>`d8a1997c4620d4ad1844128d954a188b94500144908de4e2bc3c12207df2eba3` | `503d16cfa67201c9de9374f0f7dab25b04a2d879c2a2d127e647a84ff947f468` | **GPL-3.0** — lokale persönliche Anpassung (`LOCAL_NON_REDISTRIBUTABLE_ONLY`, `LICENSE` erhalten) |

## 2. Reproduzierbares Erzeugen & Verifizieren (außerhalb der Instanz)

```sh
PATCH_DIR="$HOME/mcpreflight-patches"
INSTANCE="/run/media/ameliek/RuFS/mc/clients/prism-instances/CCTestgrounds/minecraft"

mcpreflight repair build FINAL_METHOD_OVERRIDE --instance "$INSTANCE" --output "$PATCH_DIR" --allow-local-adaptation
mcpreflight repair build GRAVEYARD_SMOLDERING_LIGHT --instance "$INSTANCE" --output "$PATCH_DIR" --allow-local-adaptation
mcpreflight repair build ENTRYPOINT_CLASS_ABSENT --instance "$INSTANCE" --output "$PATCH_DIR"
mcpreflight repair build SOPHISTICATED_FLUID_CONFIG --instance "$INSTANCE" --output "$PATCH_DIR" --allow-local-adaptation

mcpreflight repair verify "$PATCH_DIR/aerialhell-graveyard-invoker"
mcpreflight repair verify "$PATCH_DIR/graveyard-smoldering-light-guard"
mcpreflight repair verify "$PATCH_DIR/reliable-gliders-emi-mitigation"
mcpreflight repair verify "$PATCH_DIR/sophisticatedbackpacks-fluid-config-guard"
```

## 3. Manuelle Installation (nach Backup)

1. Im Projektverzeichnis die Original-JARs außerhalb der Instanz sichern:
   ```sh
   MANIFEST=$(realpath ./fixtures/cctestgrounds-originals.sha256) &&
   BACKUP_DIR=$(mktemp -d "$HOME/cctg-mod-backups.XXXXXX") &&
   cp "$INSTANCE/mods/aerialhell-0.7.9_fabric26.3.jar" \
         "$INSTANCE/mods/graveyard-FABRIC-4.0.0+mc26.3.jar" \
         "$INSTANCE/mods/reliable_gliders-2.1.1+26.3-fabric.jar" \
         "$INSTANCE/mods/sophisticatedbackpacks-3.24.1.3-fabric-26.3.jar" \
         "$BACKUP_DIR/" &&
   (cd "$BACKUP_DIR" && sha256sum -c "$MANIFEST") && printf 'Geprüftes Backup: %s\n' "$BACKUP_DIR"
   ```
   Erst weitergehen, wenn der Pfad des geprüften Backups erscheint. Diesen Pfad für den Rollback aufbewahren.
2. Verifizierte Ersatz-JARs kopieren (und in Prism mindestens **6 GiB JVM-Heap** für die 143 Mods konfigurieren):
   ```sh
   cp "$PATCH_DIR/aerialhell-graveyard-invoker/patched.jar" "$INSTANCE/mods/aerialhell-0.7.9_fabric26.3.jar"
   cp "$PATCH_DIR/graveyard-smoldering-light-guard/patched.jar" "$INSTANCE/mods/graveyard-FABRIC-4.0.0+mc26.3.jar"
   cp "$PATCH_DIR/reliable-gliders-emi-mitigation/patched.jar" "$INSTANCE/mods/reliable_gliders-2.1.1+26.3-fabric.jar"
   cp "$PATCH_DIR/sophisticatedbackpacks-fluid-config-guard/patched.jar" "$INSTANCE/mods/sophisticatedbackpacks-3.24.1.3-fabric-26.3.jar"
   ```

## 4. Rollback

Die folgenden Befehle im Projektverzeichnis ausführen. In einer neuen Shell `BACKUP_DIR` auf den aufbewahrten Pfad und `INSTANCE` auf dieselbe Minecraft-Instanz setzen.

```sh
(
    set -eu
    : "${BACKUP_DIR:?}" "${INSTANCE:?}"
    manifest=$(realpath ./fixtures/cctestgrounds-originals.sha256)
    (cd "$BACKUP_DIR" && sha256sum -c "$manifest")
    cp "$BACKUP_DIR/aerialhell-0.7.9_fabric26.3.jar" "$INSTANCE/mods/aerialhell-0.7.9_fabric26.3.jar"
    cp "$BACKUP_DIR/graveyard-FABRIC-4.0.0+mc26.3.jar" "$INSTANCE/mods/graveyard-FABRIC-4.0.0+mc26.3.jar"
    cp "$BACKUP_DIR/reliable_gliders-2.1.1+26.3-fabric.jar" "$INSTANCE/mods/reliable_gliders-2.1.1+26.3-fabric.jar"
    cp "$BACKUP_DIR/sophisticatedbackpacks-3.24.1.3-fabric-26.3.jar" "$INSTANCE/mods/sophisticatedbackpacks-3.24.1.3-fabric-26.3.jar"
    (cd "$INSTANCE/mods" && sha256sum -c "$manifest")
)
```
