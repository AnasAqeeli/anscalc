#!/bin/bash
# Build in an empty, isolated directory. The absolute paths below exist only inside bubblewrap.
set -euo pipefail
test "$PWD" = /build
test -f /inputs/runtime.tar.gz
export SOURCE_DATE_EPOCH=1700000000 LC_ALL=C
for archive in /inputs/*.tar.*; do tar xf "$archive"; done
prefix=/build/static
mkdir -p "$prefix"
cd /build/musl-1.2.6
for fix in 6042 40200 107891; do
    patch --batch --fuzz=0 -p1 < "/inputs/CVE-2026-$fix.patch"
done
./configure --prefix="$prefix" --disable-shared --enable-wrapper=gcc
make -j8
make install
export CC="$prefix/bin/musl-gcc"
export CFLAGS='-Os -ffunction-sections -fdata-sections -fPIE'
export LDFLAGS="-static -L$prefix/lib"
export PKG_CONFIG_LIBDIR="$prefix/lib/pkgconfig"
cd /build/zlib-1.4
./configure --prefix="$prefix" --static
make -j8
make install
cd /build/zstd-1.5.6/lib
make -j8 libzstd.a
cp libzstd.a "$prefix/lib/"
cp zstd*.h "$prefix/include/"
cd /build/fuse-3.15.0
patch -p1 < /build/type2-runtime-fedfad5/patches/libfuse/mount.c.diff
meson setup build --prefix="$prefix" --libdir=lib --default-library static -Dexamples=false -Dtests=false -Dutils=false -Duseroot=false
ninja -C build -j8
cp build/lib/libfuse3.a "$prefix/lib/"
cp build/meson-private/fuse3.pc "$prefix/lib/pkgconfig/"
mkdir "$prefix/include/fuse3"
cp include/*.h "$prefix/include/fuse3/"
cp build/*.h "$prefix/include/fuse3/"
cd /build/squashfuse-0.5.2
./autogen.sh
./configure --prefix="$prefix" --disable-shared
make -j8
mkdir "$prefix/include/squashfuse"
cp *.h "$prefix/include/squashfuse/"
cp .libs/*.a "$prefix/lib/"
cd /build/type2-runtime-fedfad5/src/runtime
# Use musl's allocator. The outer ELF must stay independent of host libc and FUSE.
"$CC" -std=gnu99 -D_FILE_OFFSET_BITS=64 '-DGIT_COMMIT="fedfad5"' $CFLAGS -I"$prefix/include/fuse3" \
  -T data_sections.ld -Wl,--gc-sections,-pie,--no-dynamic-linker,-z,text,-z,relro,-z,now -static -nostartfiles \
  "$prefix/lib/rcrt1.o" "$prefix/lib/crti.o" runtime.c -o runtime \
  -Wl,--start-group -lsquashfuse -lsquashfuse_ll -lzstd -lz -lfuse3 -Wl,--end-group -pthread "$prefix/lib/crtn.o"
strip --strip-unneeded runtime
printf 'AI\002' | dd of=runtime bs=1 seek=8 conv=notrunc status=none
cp runtime /build/runtime
