#!/bin/sh
# SPDX-License-Identifier: GPL-3.0-or-later
set -eu
: "${SDK_IMAGE:?}" "${TARGET:?}"
VALIDATOR_COMMIT=f4f085718c419cae10a1102f9e6b9894fcc25f29
NAME=harbour-helsinking

if [ "${1:-}" != --in-sdk ]; then
    root=$(cd "$(dirname "$0")/../.." && pwd)
    work=$(mktemp -d)
    trap 'rm -rf "$work" 2>/dev/null || sudo rm -rf "$work"' EXIT
    git clone -q https://github.com/sailfishos/sdk-harbour-rpmvalidator.git "$work/.validator"
    git -C "$work/.validator" checkout -q "$VALIDATOR_COMMIT"
    (cd "$root" && cp -r --parents RPMS tools/ci doc/harbour-warnings.md "$work/")
    chmod -R a+rwX "$work"
    docker run --rm ${DOCKER_ARGS:-} -e TARGET -e SDK_IMAGE -v "$work:/home/mersdk/src" -w /home/mersdk/src \
        "$SDK_IMAGE" bash -euc "${SDK_PREPARE:-true}; sh tools/ci/check-rpm.sh --in-sdk"
    exit 0
fi

status=0
fail() {
    echo "FAIL: $1"
    status=1
}

rpm=$(ls RPMS/$NAME-*.aarch64.rpm | grep -v -e debuginfo -e debugsource | head -n 1)
echo "== $rpm"
rpm -qp --requires "$rpm" | sed 's/^/  requires: /'

validator_status=0
out=$(cd .validator && ./rpmvalidation.sh -c -g . "../$rpm" 2>&1) || validator_status=$?
echo "$out"
if [ "$validator_status" -ne 0 ] || echo "$out" | grep -q '^ERROR'; then
    fail "rpmvalidator reported errors"
fi
undocumented=$(mktemp)
echo "$out" | sed -n 's/^WARNING //p' | while IFS= read -r warning; do
    grep -qF -- "$warning" doc/harbour-warnings.md || echo "$warning"
done > "$undocumented"
if [ -s "$undocumented" ]; then
    cat "$undocumented"
    fail "undocumented validator warnings (doc/harbour-warnings.md)"
fi

work=$(mktemp -d)
(cd "$work" && rpm2cpio "$OLDPWD/$rpm" | cpio -idm --quiet)
bin=$work/usr/bin/$NAME
nm -D "$bin" | grep -qE ' T main$' || fail "main is not exported"
nm -D "$bin" | grep -q '__libc_start_main@GLIBC_2.34' || fail "__libc_start_main@GLIBC_2.34 not linked"
if readelf -d "$bin" | grep -E 'RPATH|RUNPATH'; then
    fail "binary carries a library search path"
fi
allowed="libc.so.6 libm.so.6 libdl.so.2 libpthread.so.0 libgcc_s.so.1 libstdc++.so.6 ld-linux-aarch64.so.1 \
libQt5Core.so.5 libQt5Qml.so.5 libQt5Sensors.so.5 libpulse-simple.so.0"
for needed in $(readelf -d "$bin" | sed -n 's/.*Shared library: \[\(.*\)\]/\1/p'); do
    case " $allowed " in
        *" $needed "*) echo "  needs $needed" ;;
        *) fail "links $needed, not in the allowed list" ;;
    esac
done
permissions=$(sed -n 's/^Permissions=//p' "$work/usr/share/applications/$NAME.desktop")
[ "$permissions" = "Audio;Location" ] || fail "sandbox permissions are $permissions, not Audio;Location"
grep -q 'GNU GENERAL PUBLIC LICENSE' "$work/usr/share/$NAME/LICENSE" || fail "GPL text not shipped"
size=$(stat -c %s "$bin")
echo "  binary is $size bytes"
[ "$size" -le 62914560 ] || fail "binary is $size bytes, over the 60 MB budget"
tls_align=$(readelf -lW "$bin" | awk '$1 == "TLS" { print $NF }')
[ $((tls_align)) -ge 128 ] || fail "TLS segment alignment is ${tls_align:-missing}, needs 128 (libhybris)"

sb2 -t "$TARGET" -m sdk-install -R zypper --non-interactive in --allow-unsigned-rpm "$rpm"
if sb2 -t "$TARGET" ldd "/usr/bin/$NAME" | grep 'not found'; then
    fail "unresolved libraries"
fi
rm -rf "$work"
exit $status
