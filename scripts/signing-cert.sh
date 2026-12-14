#!/usr/bin/env bash
# The "Rycast Code Signing" certificate: a self-signed code-signing certificate that every Rycast
# build is signed with, so macOS keeps Accessibility and Input Monitoring grants across rebuilds
# and `brew upgrade` (an ad-hoc signature changes with every build, and the grants with it).
# Not a Developer ID: Gatekeeper still doesn't know it, which the cask's quarantine postflight
# already handles.
#
#   scripts/signing-cert.sh import <rycast-signing.p12>   add it to your login keychain, so
#                                                         build-app.sh and release.sh sign with it
#   scripts/signing-cert.sh new <dir>                     make a new one (rycast-signing.p12 and
#                                                         its password); only to replace it
#
# The .p12 and its password are secrets: never commit them. The Release workflow reads them from
# the RYCAST_SIGN_P12 (base64 of the .p12) and RYCAST_SIGN_P12_PASSWORD repository secrets:
#   base64 -i rycast-signing.p12 | gh secret set RYCAST_SIGN_P12 -R ryanmiville/rycast
#   gh secret set RYCAST_SIGN_P12_PASSWORD -R ryanmiville/rycast < password.txt
# A new certificate means new grants: macOS asks for Accessibility and Input Monitoring once more.
set -euo pipefail

IDENTITY="Rycast Code Signing"
usage() { sed -n '2,19p' "$0" | sed 's/^# \{0,1\}//'; exit "${1:-0}"; }

case "${1:-}" in
  import)
    P12=${2:?usage: scripts/signing-cert.sh import <rycast-signing.p12>}
    [ "$(uname -s)" = Darwin ] || { echo "signing-cert.sh: import runs on a Mac" >&2; exit 1; }
    if security find-identity -p codesigning | grep -qF "\"$IDENTITY\""; then
      echo "\"$IDENTITY\" is already in your keychain"; exit 0
    fi
    read -rsp "password for $P12: " PASS; echo
    KEYCHAIN=$(security default-keychain | tr -d ' "')
    # -T: codesign may use the key without asking each build.
    security import "$P12" -k "$KEYCHAIN" -P "$PASS" -T /usr/bin/codesign
    security find-identity -p codesigning | grep -F "\"$IDENTITY\""
    echo "imported; apps/desktop/scripts/build-app.sh now signs as \"$IDENTITY\""
    ;;
  new)
    DIR=${2:?usage: scripts/signing-cert.sh new <dir>}
    mkdir -p "$DIR"
    CNF=$(mktemp); trap 'rm -f "$CNF" "$DIR/key.pem"' EXIT
    cat > "$CNF" <<CNF
[req]
distinguished_name=dn
prompt=no
x509_extensions=v3
[dn]
CN=$IDENTITY
[v3]
basicConstraints=critical,CA:false
keyUsage=critical,digitalSignature
extendedKeyUsage=critical,codeSigning
subjectKeyIdentifier=hash
CNF
    openssl req -x509 -newkey rsa:2048 -nodes -days 7300 -config "$CNF" \
      -keyout "$DIR/key.pem" -out "$DIR/cert.pem" 2>/dev/null
    openssl rand -hex 24 | tr -d '\n' > "$DIR/password.txt"
    # Legacy (SHA-1/3DES) PKCS#12: macOS's `security import` can't read OpenSSL 3's default.
    legacy=(); openssl version | grep -q '^OpenSSL 3' && legacy=(-legacy)
    openssl pkcs12 -export "${legacy[@]}" -name "$IDENTITY" -inkey "$DIR/key.pem" -in "$DIR/cert.pem" \
      -out "$DIR/rycast-signing.p12" -passout "file:$DIR/password.txt"
    echo "wrote $DIR/rycast-signing.p12, $DIR/password.txt and $DIR/cert.pem"
    ;;
  -h|--help|"") usage ;;
  *) usage 2 ;;
esac
