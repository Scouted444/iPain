<h1><img src="docs/images/banner.webp" width="100%" alt="iPain: iPhone apps on Windows"></h1>

Drag in an .ipa file, press Play, and it runs in a window on your PC.

| Driving in Ebbfall | Daggerfall Unity |
|---|---|
| ![A buggy on a desert map with touch controls](docs/images/ebbfall.jpg) | ![Setup screen of Daggerfall Unity](docs/images/daggerfall.jpg) |

## Download

Get the file that ends in **windows.zip** from the [latest release](https://github.com/Scouted444/iPain/releases/latest). Unzip it anywhere and start `iPain.exe`.

On Android, get the one that ends in **android.apk** from the same page and open it. See [Android](#android).

Updating? Copy the `apps` and `data` folders from your old iPain into the new one to keep your games and saves.

![The iPain library with six apps](docs/images/library.png)

You need a graphics card with OpenGL 3.3. Some games need 4.3.

The **Theme** button changes how the library looks. There are 18 themes.

Games are drawn with as many pixels as your screen has, with smooth edges and sharper icons and letters. The **Picture** button next to a game changes this: **Best** draws even more pixels than your screen has and combines them, for a fast graphics card. **Fast** is for slow ones.

## Controls

The left mouse button is your finger and the wheel scrolls. F11 or Alt+Enter switches to full screen.

Games that support game controllers also work with the keyboard, or with a real gamepad:

| Key | Button |
|---|---|
| W A S D | Left stick. Hold Shift to push it only a bit |
| I J K L | Right stick |
| Arrow keys | D-pad |
| Space or Enter | A |
| Esc, Backspace or right mouse button | B |
| E and Q | X and Y |
| 1 and 2, Z and X | Shoulder buttons, triggers |
| Tab or P | Menu |

You can change keys for each game with `--key=` in `iPain_options.txt`. `OPTIONS_HELP.txt` explains how.

In other apps, hold the right mouse button and move the mouse to tilt the phone.


## Android

iPain also runs on phones, tablets and handhelds with Android 9 or later, a 64-bit ARM processor and OpenGL ES 3.2. It's made with the AYN Thor in mind.

Tap **Add app** and pick an `.ipa` file, or open one with iPain in a file manager. Built-in and other gamepads work like in the table above, with the letters that are printed on the buttons. They also work in the library: A plays, X adds an app, Y shows the themes and R1 puts the app on the home screen.

Tap **Add** next to *Home screen* to get an icon for the app on your device's home screen. It starts the app right away, and quitting leads back there.

Closing the lid or switching to another app pauses the game. It saves first, like on an iPhone. Press Back twice to quit.

### The bottom screen

On handhelds with two screens, supported games show something useful on the other one. So far that's Sneaky Sasquatch: the map with where you are, your coins, and what's in your backpack. Tap the backpack for a larger view with names, or the map to zoom in and move it around. Tap again to go back.

## Saved games

Adding a newer `.ipa` of an app replaces the old one, and it continues with your save. Some copies of the same game count as another app, though. If iPain recognizes that, it offers to use your save for the new one.

You can also do it by hand: **Export** next to *Save* writes the save to a `.zip` file, and **Import** puts it into any app in the library. That's also how to move a save between a computer and an Android device, or to keep a copy.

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
