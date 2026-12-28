# iPain

iPain runs iPhone apps on Windows. It picks up the idea of [ipasim](https://github.com/ipasimulator/ipasim), a Windows Store app that hasn't worked for years because its certificate expired. iPain is new, and an ordinary program in a folder.

It's a fork of [touchHLE](https://touchhle.org/), an emulator for games from the first years of the App Store. touchHLE is only for 32-bit apps up to iOS 4. iPain adds:

- **64-bit apps**, with minimum versions up to iOS 15
- the parts of **modern UIKit** that they need: scenes, Auto Layout, stack views, table and collection views, navigation, tabs, alerts, gestures
- **Metal**, by translating an app's shaders for the computer's graphics card
- **Swift**, and enough of everything else for some **Unity** games
- **a library window** where you add and start apps, and that tells you why an app doesn't work

## What to expect

Emulating iOS means writing a replacement for everything in iOS that an app uses. So simple apps can work, and most apps from the App Store don't.

| | |
|---|---|
| Objective-C, C and C++ | yes |
| Swift | yes, with the open-source libraries of Swift. Combine is missing |
| SwiftUI | no, only the part that starts an app |
| App Store downloads | no, they are encrypted |
| Storyboards and most .xib files for iOS 5+ | not yet |
| OpenGL ES 1.1 | yes |
| OpenGL ES 2 and 3, GLKit | yes, in 64-bit apps |
| Metal: render passes, textures, depth, stencil, blending, instancing, MSAA, MetalKit | yes |
| Metal: compute shaders, atomics, writing to buffers and textures, texture views | yes, with a graphics card that has OpenGL 4.3 |
| Metal: shaders compiled from source | the parts of the language that Unity uses |
| Metal: argument buffers, tessellation, tile and mesh shaders, ray tracing | not yet |
| Unity | some games |
| Video, in-app purchases, Game Center, Apple Arcade | no |

These open-source Unity games were used for testing:

| | |
|---|---|
| [Ebbfall](https://github.com/nearbycoder/ebbfall) 1.0.1 (Unity 7 beta) | menus, story, sound and the first mission work |
| [Daggerfall Unity](https://github.com/Interkarma/daggerfall-unity), built for iOS (Unity 2022 and 6) | starts and shows its setup with a 3D town. Playing needs the files of the original game, which wasn't tried |
| Big Tangle (Unity 7 beta, SwiftUI) | starts, but stops before the first picture |

Only use apps that you're allowed to use.

## Building

For Windows, on Linux (or in WSL), with Rust, `mingw-w64`, `cmake`, `libboost-dev` and `zip` installed:

    git submodule update --init
    dev-scripts/build-windows.sh

The result is in `target/iPain-windows`. GitHub Actions does the same thing for every push, and makes a release for every tag that starts with `v`.

For Linux, `cargo build --release`. Run `target/release/iPain` from this directory.

## How it works

| | |
|---|---|
| `src/abi64.rs`, `src/mach_o64.rs` | 64-bit apps. For the app, its memory is between 4 and 8 GB, and for iPain it's below 4 GB, so that most of touchHLE's code can stay the same, and differences in the layout of structures are taken care of in one place |
| `libraries64/` | open-source libraries that are part of iOS: libc++, zlib, bzip2, SQLite, libxml2, and those of Swift. The branch `guest-libraries` has what builds them, and the source code of the replacement for SwiftUI |
| `ios_support/` | modern UIKit, much of Foundation, and the outer part of Metal, written in Objective-C and C. It runs inside of the emulator. `build.sh` builds it without a Mac |
| `src/metal/` | reads shader libraries (`metallib.rs`, `bitcode.rs`), translates them to GLSL (`translate.rs`) and draws with OpenGL 3.3 or 4.3 (`render.rs`). `msl/` compiles shaders from source |
| `src/launcher/` | the library window |
| `demos/` | three demo apps, also built without a Mac |

Useful for development: `cargo test --release --lib`, and `METALLIB=file.metallib cargo test --release --lib translate_file -- --nocapture` to see how shaders get translated.

## Licence

Source code: [Mozilla Public License 2.0](LICENSE), like touchHLE. The libraries in `libraries64/` are under the Apache License 2.0 with exceptions for LLVM and Swift (see `libraries64/LICENSE.txt`, which also has the licences of the C libraries). The files in `ios_support/musl/` come from the C library musl and are under the MIT license. Because of some other libraries it contains, the finished program is under the GNU General Public License, version 3 or later. `iPain --copyright` shows the details.

Large parts of iPain's additions were written with AI. touchHLE doesn't accept such contributions, so please don't send any of this there, and don't bother its developers with problems in iPain.

iPhone and iOS are trademarks of Apple Inc. iPain has nothing to do with Apple.
