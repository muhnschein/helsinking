#!/bin/sh
# SPDX-License-Identifier: GPL-3.0-or-later
set -eu
image=$1
target=$2
dir=$3
triple=aarch64-meego-linux-gnu
rm -rf "$dir"
mkdir -p "$dir/hostlib" "$dir/bin" "$dir/linklib"
dir=$(cd "$dir" && pwd)
cid=$(docker create "$image" /bin/true)
trap 'docker rm "$cid" > /dev/null' EXIT
lift() {
    from=$1
    to=$2
    mkdir -p "$to"
    docker cp "$cid:$from/." - | tar -x -C "$to" --no-same-owner --exclude='./dev/*'
    chmod -R u+rwX "$to"
}
lift /opt/cross "$dir/cross"
lift "/srv/mer/targets/$target" "$dir/sysroot"
for lib in libmpc.so.3 libmpfr.so.6 libgmp.so.10 libz.so.1 libzstd.so.1; do
    docker cp -L "$cid:/usr/lib/$lib" "$dir/hostlib/$lib"
done
mkdir -p "$dir/cross/$triple/bin"
for tool in as ld ld.bfd ar nm objcopy objdump ranlib readelf strip; do
    if [ -e "$dir/cross/bin/$triple-$tool" ]; then
        ln -sf "../../bin/$triple-$tool" "$dir/cross/$triple/bin/$tool"
    fi
done
for tool in gcc g++ ar; do
    sysroot="--sysroot=$dir/sysroot -Wl,-rpath-link,$dir/sysroot/usr/lib64:$dir/sysroot/lib64"
    [ "$tool" != ar ] || sysroot=
    cat > "$dir/bin/$triple-$tool" <<WRAP
#!/bin/sh
LD_LIBRARY_PATH="$dir/hostlib" exec "$dir/cross/bin/$triple-$tool" $sysroot "\$@"
WRAP
    chmod +x "$dir/bin/$triple-$tool"
done
for lib in libQt5Core.so.5 libQt5Qml.so.5 libQt5Sensors.so.5 libpulse-simple.so.0; do
    ln -sf "$dir/sysroot/usr/lib64/$lib" "$dir/linklib/${lib%.so.*}.so"
done
"$dir/bin/$triple-gcc" --version | head -n 1
