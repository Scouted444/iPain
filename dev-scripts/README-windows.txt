iPain 2.1
==========

Start iPain.exe. Three demo apps are already there: Controls,
Cubes and Swarm.

To add an app, drag its .ipa file into the window, or click "Add app...".
Click an app to see whether it can run, and double-click it to start it.

In an app, the left mouse button is your finger. Hold down the right mouse
button and move the mouse to tilt the device.


What runs
---------
- Apps in Objective-C, C, C++ and Swift, 32-bit (iOS 2 to 4) and 64-bit (up
  to iOS 15), as long as they only use parts of iOS that iPain has.
- Graphics with UIKit, OpenGL ES 1.1, 2 and 3, and Metal.
- Some Unity games. The first start can take a minute.

What doesn't
------------
- Apps with a SwiftUI interface.
- Apps straight from the App Store, because those are encrypted.
- Copies that were changed with tools for jailbroken iPhones.
- Apple Arcade, Game Center, purchases, and videos.
- Storyboards and many other things. After running an app,
  iPain lists what it was missing.


Files
-----
apps                 apps in the library
data                 what apps have saved
logs                 what happened when an app ran last
iPain_options.txt   settings for single apps, explained in OPTIONS_HELP.txt

Nothing is stored anywhere else. To uninstall iPain, delete its folder.

Metal needs a graphics card with OpenGL 3.3, which is anything from the last
15 years or so. Some games, like Swarm, need OpenGL 4.3. Update the drivers of
your graphics card if they don't work.

iPain is based on touchHLE (https://touchhle.org/), but it isn't touchHLE:
please don't report problems with it there.
