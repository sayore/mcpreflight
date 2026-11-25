# Installations- und Rollback-Anleitung für qualifizierte lokale Reparaturen

> **Wichtiger Hinweis**: `mcpreflight` verändert niemals automatisch die produktive Prism-/Minecraft-Instanz. Alle Patch-Artefakte werden außerhalb der Instanz erzeugt, per SHA-256 verifiziert und müssen bei gewünschter Nutzung bewusst manuell in einer gesicherten Instanz eingesetzt werden.

## 1. Qualifizierte lokale Artefakte

| Patch-ID | Ziel-Mod (Original SHA-256) | Gepatchte JAR SHA-256 | Status & Lizenz |
| --- | --- | --- | --- |
| `aerialhell-graveyard-invoker` | `aerialhell-0.7.9_fabric26.3.jar`<br>`e88d331981e3700e1f7b1acbc1a91b0d60f2c0a4bfced6c4a2652539b9daf8f1` | `f7b5cdb04188c35820328a312a982532ff5baae54da3afefc97380e2b85b07dd` | Dynamisch qualifiziert (`run-7Em665`). **CC BY-NC-SA 4.0 — nur lokale persönliche Anpassung, nicht weiterverbreiten!** |
| `reliable-gliders-emi-mitigation` | `reliable_gliders-2.1.1+26.3-fabric.jar`<br>`18959ca600fa26aaecb6e2db70cba3843070f72c1d19feff23c1e75d3fca2312` | `a4b7dd7a7d7df43111d054c0437fb2aca48b4c684d2e1991dafc0227299bc864` | Dynamisch qualifiziert als **MITIGATION** (`run-7Em665`, MIT-Lizenz erhalten; kein EMI-Anvil-Fix). |

## 2. Reproduzierbares Erzeugen & Verifizieren (außerhalb der Instanz)

```sh
PATCH_DIR="$HOME/mcpreflight-patches"
INSTANCE="/run/media/ameliek/RuFS/mc/clients/prism-instances/CCTestgrounds/minecraft"

mcpreflight repair build FINAL_METHOD_OVERRIDE \
  --instance "$INSTANCE" \
  --output "$PATCH_DIR" \
  --allow-local-adaptation

mcpreflight repair build ENTRYPOINT_CLASS_ABSENT \
  --instance "$INSTANCE" \
  --output "$PATCH_DIR"

mcpreflight repair verify "$PATCH_DIR/aerialhell-graveyard-invoker"
mcpreflight repair verify "$PATCH_DIR/reliable-gliders-emi-mitigation"
```

## 3. Manuelle Installation (erst nach Backup & Klärung des PFM × Graveyard-Blockers)

1. Vollständiges Backup der Original-JARs außerhalb der Instanz anlegen:
   ```sh
   BACKUP_DIR="$HOME/cctg-mod-backups"
   mkdir -p "$BACKUP_DIR"
   cp -a "$INSTANCE/mods/aerialhell-0.7.9_fabric26.3.jar" "$BACKUP_DIR/"
   cp -a "$INSTANCE/mods/reliable_gliders-2.1.1+26.3-fabric.jar" "$BACKUP_DIR/"
   sha256sum "$BACKUP_DIR"/*.jar
   ```
2. Verifizierte Ersatz-JARs kopieren:
   ```sh
   cp "$PATCH_DIR/aerialhell-graveyard-invoker/patched.jar" "$INSTANCE/mods/aerialhell-0.7.9_fabric26.3.jar"
   cp "$PATCH_DIR/reliable-gliders-emi-mitigation/patched.jar" "$INSTANCE/mods/reliable_gliders-2.1.1+26.3-fabric.jar"
   ```
3. **Hinweis**: Für das vollständige 143-Mod-CCTestgrounds ist zusätzlich die Lösung des separat dokumentierten **PFM 1.5.1 × Graveyard 4.0.0**-Konflikts (`SmolderingWood.light`) erforderlich, bevor der gesamte Modbestand fehlerfrei startet.

## 4. Rollback

1. Original-JARs aus dem Backup zurückkopieren und SHA-256 prüfen:
   ```sh
   cp "$BACKUP_DIR/aerialhell-0.7.9_fabric26.3.jar" "$INSTANCE/mods/aerialhell-0.7.9_fabric26.3.jar"
   cp "$BACKUP_DIR/reliable_gliders-2.1.1+26.3-fabric.jar" "$INSTANCE/mods/reliable_gliders-2.1.1+26.3-fabric.jar"
   sha256sum "$INSTANCE/mods/aerialhell-0.7.9_fabric26.3.jar" "$INSTANCE/mods/reliable_gliders-2.1.1+26.3-fabric.jar"
   ```
   Erwartete Original-Hashes:
   - `e88d331981e3700e1f7b1acbc1a91b0d60f2c0a4bfced6c4a2652539b9daf8f1  aerialhell-0.7.9_fabric26.3.jar`
   - `18959ca600fa26aaecb6e2db70cba3843070f72c1d19feff23c1e75d3fca2312  reliable_gliders-2.1.1+26.3-fabric.jar`
2. Separates Patch-Verzeichnis (`$PATCH_DIR`) und Validierungs-State (`~/.local/state/mcpreflight/validation/`) bei Bedarf verwerfen.
