#!/usr/bin/env bash
# Make the free certificate Nark is signed with on this Mac (`task cert`). With it macOS knows
# every build as the same app and keeps the permission to record the screen. It is self-signed and
# good on this Mac only; its key is made here and kept in the login keychain. IDENTITY names another
# one that is there already.
set -euo pipefail

name=${IDENTITY:-Nark Local Signing}
id=studio.smitner.nark
keychain="$HOME/Library/Keychains/login.keychain-db"
root=$(CDPATH="" cd "$(dirname "$0")/.." && pwd)
app="$root/target/Nark.ready"

there() {
  /usr/bin/security find-identity -v -p codesigning | grep -qF "\"$name\""
}

# Sign the version that waits in target/ and install it, so that macOS asks for the key now, while
# somebody sits here, and not at some later build.
sign_and_install() {
  if [ ! -d "$app" ]; then
    echo "cert: the certificate is there, but no $app yet; scripts/setup.sh makes it" >&2
    exit 1
  fi
  /usr/bin/codesign --force --options runtime --sign "$name" --identifier "$id" "$app"
  "$root/scripts/install.sh"
}

if there; then
  echo "cert: \"$name\" is already there"
  sign_and_install
  exit 0
fi

cat << 'SAY'
macOS will ask you two things, one after the other:

  1. Your password, to trust the new certificate for signing code. Nothing else is trusted.
  2. "codesign wants to sign using key ..." Type your password and pick Allow. It asks again at
     each build. Always Allow would spare you that, but it has a price: any program that runs as
     you could then sign itself as Nark without asking, and see your screen with the permission
     you gave Nark.

Then this version of Nark is installed and opened.

To undo it, delete "Nark Local Signing" in Keychain Access.

SAY

dir=$(mktemp -d)
trap 'rm -rf "${dir:?}"' EXIT
cat > "$dir/cert.conf" << CONF
[req]
distinguished_name = subject
x509_extensions = signing
prompt = no
[subject]
CN = $name
[signing]
basicConstraints = critical, CA:false
keyUsage = critical, digitalSignature
extendedKeyUsage = critical, codeSigning
CONF
# macOS's own openssl: the keychain does not read the format a newer one writes.
/usr/bin/openssl req -x509 -newkey rsa:2048 -sha256 -nodes -days 3650 \
  -config "$dir/cert.conf" -keyout "$dir/key.pem" -out "$dir/cert.pem" 2> /dev/null
# The file lives for a moment in a private directory; the keychain wants a password on it.
/usr/bin/openssl pkcs12 -export -name "$name" -inkey "$dir/key.pem" -in "$dir/cert.pem" \
  -out "$dir/cert.p12" -passout pass:nark
/usr/bin/security import "$dir/cert.p12" -k "$keychain" -P nark -T /usr/bin/codesign
if ! /usr/bin/security add-trusted-cert -r trustRoot -p codeSign -k "$keychain" "$dir/cert.pem"; then
  # A second try would leave two of the same name, which codesign refuses to choose between.
  /usr/bin/security delete-identity -c "$name" "$keychain" > /dev/null || true
  echo "cert: the certificate was not trusted, so it is removed again; run this once more" >&2
  exit 1
fi

there || { echo "cert: macOS does not list the certificate as valid for signing" >&2; exit 1; }
# What an ad hoc build was allowed does not carry over, but would still show as allowed.
/usr/bin/tccutil reset ScreenCapture "$id" > /dev/null 2>&1 || true
rm -f "$HOME/Library/Application Support/Nark/asked"
echo "cert: ok; macOS asks once more whether Nark may record the screen, for the last time"
sign_and_install
