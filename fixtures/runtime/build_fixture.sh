#!/bin/sh
set -eu

if [ "$#" -ne 2 ]; then
    printf 'Usage: %s <prism-minecraft-dir> <output-jar>\n' "$0" >&2
    exit 2
fi

INSTANCE_MC=$1
OUT_JAR=$2
SCRIPT_DIR=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
PRISM_HOME=${MCPREFLIGHT_PRISM_HOME:-"$HOME/.local/share/PrismLauncher"}
JAVA_BIN=$(grep '^JavaPath=' "$(dirname "$INSTANCE_MC")/instance.cfg" | cut -d= -f2)
JAVAC="$(dirname "$JAVA_BIN")/javac"
JAR="$(dirname "$JAVA_BIN")/jar"

MC_JAR=$(find "$PRISM_HOME/libraries" -name 'minecraft-26.3*.jar' | head -n 1)
FABRIC_LOADER=$(find "$PRISM_HOME/libraries" -name 'fabric-loader-0.20.1.jar' | head -n 1)
FABRIC_API="$INSTANCE_MC/mods/fabric-api-0.167.0+26.3.jar"

TMP=$(mktemp -d /tmp/mcpreflight-fixture-build.XXXXXX)
trap 'rm -rf "$TMP"' EXIT

# Extract nested fabric-api sub-jars (fabric-lifecycle-events-v1, etc.) for javac classpath.
mkdir -p "$TMP/fapi" "$TMP/classes"
python3 - "$FABRIC_API" "$TMP/fapi" <<'EOF'
import zipfile, sys, os
with zipfile.ZipFile(sys.argv[1]) as z:
    for n in z.namelist():
        if n.startswith("META-INF/jars/") and n.endswith(".jar"):
            out = os.path.join(sys.argv[2], os.path.basename(n))
            with open(out, "wb") as f:
                f.write(z.read(n))
EOF

CP="$MC_JAR:$FABRIC_LOADER:$FABRIC_API"
for j in "$TMP/fapi"/*.jar; do
    CP="$CP:$j"
done
# Also add Prism libraries (guava, slf4j, datafixerupper, etc.)
for j in $(find "$PRISM_HOME/libraries" -name '*.jar' | sort); do
    CP="$CP:$j"
done

"$JAVAC" --release 25 -cp "$CP" -d "$TMP/classes" "$SCRIPT_DIR/McpreflightRuntimeFixture.java"
cp "$SCRIPT_DIR/fabric.mod.json" "$TMP/classes/fabric.mod.json"
mkdir -p "$(dirname "$OUT_JAR")"
"$JAR" --create --file "$OUT_JAR" -C "$TMP/classes" .
sha256sum "$OUT_JAR"
