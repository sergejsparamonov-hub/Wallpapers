#!/usr/bin/env bash
# Makes the files of a release for the in-app updater.
#   tools/release.sh <download-base-url>
#   e.g. tools/release.sh https://github.com/OWNER/Wallpapers/releases/download/v0.1.1
# Output in dist/release/: Wallpapers-Setup-<v>.exe, latest.json, latest.json.sig
# Upload all three to the GitHub release; the app reads <Url>/latest.json and <Url>/latest.json.sig,
# where Url (Settings → Updates) is e.g. https://github.com/OWNER/Wallpapers/releases/latest/download
#
# Notes: English from the CHANGELOG.md section "## <version>", other languages from
# release-notes/<version>.<lv|ru|uk>.txt when the file exists (English is used otherwise).
# The private keys never leave their hosts: ~/.config/wallpapers/release-ed25519.pem (work, key 1) and
# release-ed25519-home.pem (home, key 2) and release-ed25519-vps.pem (VPS, key 3, since 0.1.3). Never on the Drive or GitHub!
set -euo pipefail
cd "$(dirname "$(readlink -f "$0")")/.."
BASE=${1:?usage: tools/release.sh <download-base-url>}
# key 1 (work), key 2 (home, since 0.1.2) or key 3 (VPS, since 0.1.3); the app accepts all of them.
# 0.1.0 / 0.1.1 know only key 1, 0.1.2 knows keys 1 and 2: a version is signed with a key that the INSTALLED version knows.
KEY=${WALLPAPERS_KEY:-}
if [ -z "$KEY" ]; then
    for k in "$HOME/.config/wallpapers/release-ed25519.pem" "$HOME/.config/wallpapers/release-ed25519-home.pem" "$HOME/.config/wallpapers/release-ed25519-vps.pem"; do
        [ -r "$k" ] && { KEY=$k; break; }
    done
fi
[ -r "${KEY:-}" ] || { echo "no private key in ~/.config/wallpapers/" >&2; exit 1; }
echo "Signing key: $KEY"
VERSION=$(sed -n 's/^version *= *"\(.*\)"/\1/p' Cargo.toml | head -1)
# the setup that is already published (download/, same file as on GitHub) wins: a new build would have another SHA-256
SETUP="download/Wallpapers-Setup-$VERSION.exe"
[ -f "$SETUP" ] || SETUP="dist/Wallpapers-Setup-$VERSION.exe"
[ -f "$SETUP" ] || ./build.sh
echo "Setup: $SETUP  sha256 $(sha256sum "$SETUP" | cut -d' ' -f1)"
OUT=dist/release
rm -rf "$OUT"; mkdir -p "$OUT"
cp "$SETUP" "$OUT/"
SHA=$(sha256sum "$SETUP" | cut -d' ' -f1)
python3 - "$VERSION" "${BASE%/}/Wallpapers-Setup-$VERSION.exe" "$SHA" "$OUT/latest.json" <<'PY'
import json, os, re, sys
ver, url, sha, out = sys.argv[1:]
text = open("CHANGELOG.md", encoding="utf-8").read()
m = re.search(r"^## \[?" + re.escape(ver) + r"\]?.*?$(.*?)(?=^## |\Z)", text, re.S | re.M)
en = "\n".join(l.strip() for l in (m.group(1) if m else "").splitlines() if l.strip().startswith(("-", "*", "•")))
en = en.replace("- ", "• ").replace("* ", "• ")
notes = {"en": en or f"Wallpapers {ver}"}
for lang in ("lv", "ru", "uk"):
    p = f"release-notes/{ver}.{lang}.txt"
    notes[lang] = open(p, encoding="utf-8").read().strip() if os.path.exists(p) else notes["en"]
if not url.startswith("https://"):
    sys.exit("the download address must start with https://")
data = json.dumps({"version": ver, "url": url, "sha256": sha, "notes": notes}, ensure_ascii=False, indent=1)
open(out, "w", encoding="utf-8").write(data)
PY
openssl pkeyutl -sign -rawin -inkey "$KEY" -in "$OUT/latest.json" -out "$OUT/latest.json.sig"
openssl pkey -in "$KEY" -pubout -out "$OUT/.pub.pem"
openssl pkeyutl -verify -pubin -rawin -inkey "$OUT/.pub.pem" -in "$OUT/latest.json" -sigfile "$OUT/latest.json.sig" >/dev/null
rm -f "$OUT/.pub.pem"
echo "Release $VERSION ready in $OUT/ (signature checked):"
ls -la "$OUT"
cat "$OUT/latest.json"
