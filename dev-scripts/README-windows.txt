ipasim 2.0
==========

Start ipasim.exe. Two demo apps are already there: Controls and Cubes.

To add an app, drag its .ipa file into the window, or click "Add app...".
Click an app to see whether it can run, and double-click it to start it.

In an app, the left mouse button is your finger. Hold down the right mouse
button and move the mouse to tilt the device.


What runs
---------
- Apps in Objective-C, C and C++, 32-bit (iOS 2 to 4) and 64-bit (up to
  iOS 15), as long as they only use parts of iOS that ipasim has.
- Graphics with UIKit, OpenGL ES 1.1 and simple uses of Metal.

What doesn't
------------
- Apps in Swift or SwiftUI.
- Apps straight from the App Store, because those are encrypted.
- Unity games. That's what's being worked towards.
- Storyboards, compute shaders and many other things. After running an app,
  ipasim lists what it was missing.


Files
-----
apps                 apps in the library
data                 what apps have saved
logs                 what happened when an app ran last
ipasim_options.txt   settings for single apps, explained in OPTIONS_HELP.txt

Nothing is stored anywhere else. To uninstall ipasim, delete its folder.

Metal needs a graphics card with OpenGL 3.3, which is anything from the last
15 years or so.

ipasim is based on touchHLE (https://touchhle.org/), but it isn't touchHLE:
please don't report problems with it there.
