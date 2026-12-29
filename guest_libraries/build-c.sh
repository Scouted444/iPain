#!/bin/bash
# Open-source C libraries that are part of iOS, for arm64: zlib, bzip2, SQLite
# and libxml2. No changes to any of them.
set -ex
cd "$(dirname "$0")/.."
mkdir -p out c-src
CC="xcrun -sdk iphoneos clang -arch arm64 -miphoneos-version-min=13.0 -Os"
LD="$CC -dynamiclib -Wl,-x -Wl,-no_fixup_chains -Wl,-not_for_dyld_shared_cache"
get() { curl -sSL "$1" | tar xz -C c-src; }

get https://github.com/madler/zlib/releases/download/v1.3.1/zlib-1.3.1.tar.gz
(cd c-src/zlib-1.3.1 && $LD -DHAVE_UNISTD_H -DHAVE_STDARG_H -o ../../out/libz.1.dylib *.c -install_name /usr/lib/libz.1.dylib -compatibility_version 1 -current_version 1.2.12)
cp c-src/zlib-1.3.1/LICENSE out/LICENSE-zlib.txt

get https://sourceware.org/pub/bzip2/bzip2-1.0.8.tar.gz
(cd c-src/bzip2-1.0.8 && $LD -o ../../out/libbz2.1.0.dylib blocksort.c huffman.c crctable.c randtable.c compress.c decompress.c bzlib.c -install_name /usr/lib/libbz2.1.0.dylib -compatibility_version 1)
cp c-src/bzip2-1.0.8/LICENSE out/LICENSE-bzip2.txt

curl -sSL -o c-src/sqlite.zip https://www.sqlite.org/2024/sqlite-amalgamation-3460100.zip
(cd c-src && unzip -q sqlite.zip)
(cd c-src/sqlite-amalgamation-3460100 && $LD -o ../../out/libsqlite3.dylib sqlite3.c -install_name /usr/lib/libsqlite3.dylib -compatibility_version 9 \
	-DSQLITE_THREADSAFE=2 -DSQLITE_ENABLE_FTS3 -DSQLITE_ENABLE_FTS3_PARENTHESIS -DSQLITE_ENABLE_FTS4 -DSQLITE_ENABLE_FTS5 -DSQLITE_ENABLE_RTREE -DSQLITE_ENABLE_COLUMN_METADATA -DSQLITE_ENABLE_SNAPSHOT \
	-DSQLITE_ENABLE_PREUPDATE_HOOK -DSQLITE_ENABLE_SESSION -DSQLITE_DEFAULT_MEMSTATUS=0 -DSQLITE_MAX_MMAP_SIZE=0 -DSQLITE_OMIT_WAL_SHM_TEST=1)

curl -sSL https://download.gnome.org/sources/libxml2/2.9/libxml2-2.9.14.tar.xz | tar xJ -C c-src
(cd c-src/libxml2-2.9.14 && ./configure --host=arm-apple-darwin --without-python --without-lzma --without-iconv --without-zlib --without-icu --disable-static --without-ftp --without-http \
	CC="xcrun -sdk iphoneos clang -arch arm64 -miphoneos-version-min=13.0" CFLAGS="-Os" > /dev/null
 SRCS=$(ls *.c | grep -v -E '^(test|run|xmllint|xmlcatalog|trio|rngparser|nanohttp|nanoftp|xzlib)' )
 $LD -DHAVE_CONFIG_H -D_REENTRANT -I. -Iinclude -o ../../out/libxml2.2.dylib $SRCS nanohttp.c nanoftp.c xzlib.c -install_name /usr/lib/libxml2.2.dylib -compatibility_version 10)
cp c-src/libxml2-2.9.14/Copyright out/LICENSE-libxml2.txt
for l in out/*.dylib; do xcrun nm -u $l; done | sort -u > out/c-needs.txt
ls -la out
