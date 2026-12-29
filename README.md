<h1><img src="docs/images/banner.webp" width="100%" alt="iPain: iPhone apps on Windows"></h1>

Drag in an .ipa file, press Play, and it runs in a window on your PC.

| Driving in Ebbfall | Daggerfall Unity |
|---|---|
| ![A buggy on a desert map with touch controls](docs/images/ebbfall.jpg) | ![Setup screen of Daggerfall Unity](docs/images/daggerfall.jpg) |

## Download

Open the newest run on the [builds page](https://github.com/Scouted444/iPain/actions/workflows/windows.yml?query=branch%3Amain+is%3Asuccess) and download **iPain-windows** at the bottom. You need to be signed in to GitHub. Unzip it anywhere and start `iPain.exe`.

![The iPain library with six apps](docs/images/library.png)

You need a graphics card with OpenGL 3.3. Some games need 4.3.

In an app, the left mouse button is your finger. Hold the right button and move the mouse to tilt the phone.

## What runs

iPain is early. Simple apps and some Unity games work, but most App Store apps don't.

| Feature | Status |
|---|---|
| 32-bit apps (iOS 2 to 4) | Some |
| 64-bit apps (up to iOS 15) | Some, if iPain has the parts of iOS they use |
| Swift | Works, except Combine |
| Metal | Works, except argument buffers, tessellation, mesh shaders and ray tracing |
| OpenGL ES 1.1, 2 and 3 | Works (2 and 3 in 64-bit apps only) |
| Unity | Some games |
| Storyboards | Not yet |
| SwiftUI | Not yet |
| Video, in-app purchases, Game Center | No |
| Encrypted apps straight from the App Store | No |

If an app stops, click it in the library to see why.

### Tested games

| Game | Result |
|---|---|
| [Ebbfall](https://github.com/nearbycoder/ebbfall) | Playable. Only the start of the first mission was tested |
| [Daggerfall Unity](https://github.com/Interkarma/daggerfall-unity) | Reaches setup. Going further needs the original game's files |
| Big Tangle | Crashes at startup |

Only use apps you're allowed to use.

## Building

See [docs/building.md](docs/building.md) for build steps and a tour of the code.

## Credits

iPain is a fork of [touchHLE](https://touchhle.org/), which runs early iPhone games. The idea of iPhone apps on Windows comes from [ipasim](https://github.com/ipasimulator/ipasim).

Please don't send iPain bugs or code to touchHLE. Much of iPain was written with AI, and they don't accept that.

## License

The source code is under the [Mozilla Public License 2.0](LICENSE). The finished program is under the GPL, version 3 or later, because of libraries it includes. [Details](docs/building.md#licenses)

iPain has nothing to do with Apple. iPhone and iOS are trademarks of Apple Inc.
