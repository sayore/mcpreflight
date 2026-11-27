#!/bin/sh
set -eu

case "$#:${1:-}" in
    0:|1:--build-only) ;;
    *) echo 'Usage: ./install.sh [--build-only]' >&2; exit 2 ;;
esac

root=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
components="$root/.components"
mkdir -p "$components/source" "$components/jars" "$components/fabric" "$components/repair"

checkout() {
    name=$1
    url=$2
    revision=$(cat "$root/adapters/$name/revision")
    source="$components/source/$name"
    if [ ! -d "$source/.git" ]; then
        git init -q "$source"
    fi
    if ! git -C "$source" cat-file -e "$revision^{commit}" 2>/dev/null; then
        git -C "$source" fetch -q --depth 1 "$url" "$revision"
    fi
    git -C "$source" checkout -q --detach "$revision"
    if [ -n "$(git -C "$source" status --porcelain --untracked-files=all)" ]; then
        printf '%s\n' "Component checkout is dirty: $source" >&2
        exit 1
    fi
}

checkout intermed https://github.com/jarettr/InterMed.git
checkout uika https://github.com/exoego/uika.git

while read -r expected url; do
    name=${url##*/}
    dest="$components/jars/$name"
    if ! printf '%s  %s\n' "$expected" "$dest" | sha256sum -c --status 2>/dev/null; then
        case "$url" in
            */maven2/*) library=${url#*/maven2/};;
            *) library=${url#*maven.fabricmc.net/};;
        esac
        local_jar="${MCPREFLIGHT_PRISM_HOME:-$HOME/.local/share/PrismLauncher}/libraries/$library"
        if printf '%s  %s\n' "$expected" "$local_jar" | sha256sum -c --status 2>/dev/null; then
            cp "$local_jar" "$dest.tmp"
        else
            if ! curl --retry 3 --retry-max-time 45 --fail --silent --show-error --location "$url" -o "$dest.tmp"; then
                case "$url" in
                    https://repo.maven.apache.org/maven2/*)
                        printf '%s\n' "Retrying $name from the Google-hosted Maven Central mirror" >&2
                        curl --retry 3 --fail --silent --show-error --location "https://maven-central.storage-download.googleapis.com/maven2/$library" -o "$dest.tmp" ;;
                    *) exit 1 ;;
                esac
            fi
        fi
        printf '%s  %s\n' "$expected" "$dest.tmp" | sha256sum -c --status
        mv "$dest.tmp" "$dest"
    fi
done < "$root/adapters/fabric/artifacts.tsv"

cargo build --locked --release --manifest-path "$components/source/intermed/Cargo.toml" -p intermed-cli --target-dir "$components/intermed-target"
source="$components/source/uika/cli-java/src/main"
overlay=$(mktemp -d "$components/uika-overlay.XXXXXX")
trap 'rm -rf -- "$overlay"' EXIT
cp -R "$source/java/." "$overlay/"
(cd "$overlay" && patch -s -p1 < "$root/adapters/uika/absolute.patch")
find "$overlay" -name '*.java' -print > "$components/uika-sources"
printf '%s\n' "$root/adapters/uika/AbsoluteLinkage.java" "$root/adapters/uika/ReferenceSemantics.java" >> "$components/uika-sources"
mkdir -p "$components/uika"
javac --release 17 -cp "$components/jars/*" -d "$components/uika" @"$components/uika-sources"
cp -R "$source/resources/." "$components/uika/"
javac --release 17 -cp "$components/jars/*" -d "$components/fabric" "$root/adapters/fabric/FabricSnapshot.java"
javac --release 17 -cp "$components/jars/*" -d "$components/repair" "$root/adapters/repair/AerialHellInvokerPatch.java" "$root/adapters/repair/GraveyardSmolderingLightPatch.java" "$root/adapters/repair/SophisticatedFluidConfigPatch.java"

cargo build --locked --release --manifest-path "$root/Cargo.toml" --target-dir "$root/target"
if [ "${1:-}" = --build-only ]; then
    exec "$root/target/release/mcpreflight" doctor
fi
mkdir -p "$HOME/.local/bin"
link="$HOME/.local/bin/mcpreflight"
if [ -e "$link" ] || [ -L "$link" ]; then
    if [ "$(readlink "$link")" != "$root/target/release/mcpreflight" ]; then
        printf '%s\n' "Existing binary path is owned by another installation: $link" >&2
        exit 1
    fi
else
    ln -s "$root/target/release/mcpreflight" "$link"
fi
"$link" doctor
