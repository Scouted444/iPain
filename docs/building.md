# Building iPain

## Windows

Build on Linux or in WSL. You need Rust, `mingw-w64`, `cmake`, `libboost-dev` and `zip`.

```sh
git submodule update --init
dev-scripts/build-windows.sh
```

The result is in `target/iPain-windows`.

GitHub Actions also builds every push. Pushing a tag that starts with `v` makes a release.

## Linux

```sh
git submodule update --init
cargo build --release
target/release/iPain
```

Run it from the top folder of the repo.

## Tests

```sh
cargo test --release --lib
```

To see how a shader file gets translated:

```sh
METALLIB=file.metallib cargo test --release --lib translate_file -- --nocapture
```

## Where things are

| Folder or file | What it does |
|---|---|
| `src/launcher/` | The library window |
| `src/metal/` | Reads Metal shaders, translates them to GLSL and draws with OpenGL |
| `src/metal/msl/` | Compiles Metal shaders from source |
| `src/abi64.rs`, `src/mach_o64.rs` | Loads and runs 64-bit apps |
| `src/frameworks/`, `src/libc/`, `src/objc/` | iOS itself, mostly from touchHLE |
| `ios_support/` | UIKit, Foundation and Metal classes for newer apps, in Objective-C and C. They run inside the emulator. `build.sh` builds them without a Mac |
| `libraries64/` | Open-source libraries that are part of iOS: libc++, zlib, bzip2, SQLite, libxml2 and Swift. The `guest-libraries` branch builds them |
| `demos/` | The four demo apps |

A 64-bit app sees its memory between 4 and 8 GB. Inside iPain the same memory is below 4 GB, so most of touchHLE's 32-bit code works unchanged.

## Licenses

| Part | License |
|---|---|
| Source code | [MPL 2.0](../LICENSE) |
| `libraries64/` | Apache 2.0 with the LLVM and Swift exceptions, and others for the C libraries. See [LICENSE.txt](../libraries64/LICENSE.txt) |
| `ios_support/musl/` | MIT |
| The finished program | GPL 3.0 or later, because of libraries it includes |

`iPain --copyright` prints the full list.

## Android

`dev-scripts/build-android.sh` makes `target/iPain-android.apk` without Gradle. The comment at its beginning lists what it needs.

- `android/native` is what gets built: iPain as a library that SDL's activity loads.
- `android/java` has two activities. The library and the app that's running are separate processes, so an app that crashes doesn't take the library with it.
- `src/gles/es.rs` makes OpenGL ES 3.2 look like desktop OpenGL. To test that on Linux, set `IPAIN_OPENGL_ES=1` and `SDL_VIDEO_X11_FORCE_EGL=1`.
- `IPAIN_HANDHELD=2.3` makes the library look like on a handheld whose screen has that many pixels per point.

An update can only be installed if it has the same signature as the old version. Set `IPAIN_KEYSTORE` to the file with the key. GitHub Actions takes it from the secret `ANDROID_KEYSTORE`, as Base64.

When a release is published, GitHub Actions attaches the files for Windows and Android to it if they are missing.
