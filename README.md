# ipasim

ipasim runs iPhone apps on Windows. It replaces [the original ipasim](https://github.com/ipasimulator/ipasim), which hasn't worked for years: that one was a Windows Store app with an expired certificate. This one is an ordinary program in a folder.

It's a fork of [touchHLE](https://touchhle.org/), an emulator for games from the first years of the App Store. touchHLE is only for 32-bit apps up to iOS 4. ipasim adds:

- **64-bit apps**, with minimum versions up to iOS 15
- the parts of **modern UIKit** that they need: scenes, Auto Layout, stack views, table and collection views, navigation, tabs, alerts, gestures
- **Metal**, by translating an app's compiled shaders for the computer's graphics card
- **a library window** where you add and start apps, and that tells you why an app doesn't work

## What to expect

Emulating iOS means writing a replacement for everything in iOS that an app uses. So simple apps can work, and most apps from the App Store don't.

| | |
|---|---|
| Objective-C, C and C++ | yes |
| Swift and SwiftUI | no, Apple's libraries for them only exist inside of iOS |
| App Store downloads | no, they are encrypted |
| Storyboards and most .xib files for iOS 5+ | not yet |
| Metal: render passes, textures, depth, stencil, blending, instancing, MSAA, MetalKit | yes |
| Metal: compute, writing to buffers in shaders, argument buffers, shaders compiled from source | not yet |
| Unity | not yet |

Only use apps that you're allowed to use.

## Building

For Windows, on Linux (or in WSL), with Rust, `mingw-w64`, `cmake`, `libboost-dev` and `zip` installed:

    git submodule update --init
    dev-scripts/build-windows.sh

The result is in `target/ipasim-windows`. GitHub Actions does the same thing for every push, and makes a release for every tag that starts with `v`.

For Linux, `cargo build --release`. Run `target/release/ipasim` from this directory.

## How it works

| | |
|---|---|
| `src/abi64.rs`, `src/mach_o64.rs` | 64-bit apps. They get loaded below 4 GB, so that most of touchHLE's code can stay the same, and differences in the layout of structures are taken care of in one place |
| `ios_support/` | modern UIKit and the outer part of Metal, written in Objective-C. It runs inside of the emulator. `build.sh` builds it without a Mac |
| `src/metal/` | reads shader libraries (`metallib.rs`, `bitcode.rs`), translates them to GLSL (`translate.rs`) and draws with OpenGL 3.3 (`render.rs`) |
| `src/launcher/` | the library window |
| `demos/` | two demo apps, also built without a Mac |

Useful for development: `cargo test --release --lib`, and `METALLIB=file.metallib cargo test --release --lib translate_file -- --nocapture` to see how shaders get translated.

## Licence

Source code: [Mozilla Public License 2.0](LICENSE), like touchHLE. Because of some libraries it contains, the finished program is under the GNU General Public License, version 3 or later. `ipasim --copyright` shows the details.

Large parts of ipasim's additions were written with AI. touchHLE doesn't accept such contributions, so please don't send any of this there, and don't bother its developers with problems in ipasim.

iPhone and iOS are trademarks of Apple Inc. ipasim has nothing to do with Apple.
