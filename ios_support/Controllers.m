/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
// The GameController framework. There's one controller. The emulator connects it
// once somebody presses a key that it uses, or a button of a real controller,
// and tells us about everything that changes, see src/modern/controllers.rs.
#import "internal.h"
#import "devices.h"
@interface NSSet (IPControllers)
+ (instancetype)set; + (instancetype)setWithArray:(NSArray *)a; + (instancetype)setWithObject:(id)o;
@end

typedef struct { float axes[6]; uint32_t buttons; BOOL is_connected; } IPControllerState;
enum { AXIS_LX, AXIS_LY, AXIS_RX, AXIS_RY, AXIS_LT, AXIS_RT };
enum { BUTTON_A, BUTTON_B, BUTTON_X, BUTTON_Y, BUTTON_LB, BUTTON_RB, BUTTON_L3, BUTTON_R3, BUTTON_MENU, BUTTON_OPTIONS, BUTTON_HOME, BUTTON_UP, BUTTON_DOWN, BUTTON_LEFT, BUTTON_RIGHT };

extern NSString *const GCControllerDidConnectNotification, *const GCControllerDidDisconnectNotification;
#define NAME(n) NSString *const n = @#n;
NAME(GCControllerDidBecomeCurrentNotification) NAME(GCControllerDidStopBeingCurrentNotification)
#define INPUT(n, s) NSString *const GCInput##n = @s;
INPUT(ButtonA, "Button A") INPUT(ButtonB, "Button B") INPUT(ButtonX, "Button X") INPUT(ButtonY, "Button Y") INPUT(DirectionPad, "Direction Pad") INPUT(LeftThumbstick, "Left Thumbstick") INPUT(RightThumbstick, "Right Thumbstick")
INPUT(LeftShoulder, "Left Shoulder") INPUT(RightShoulder, "Right Shoulder") INPUT(LeftTrigger, "Left Trigger") INPUT(RightTrigger, "Right Trigger") INPUT(LeftThumbstickButton, "Left Thumbstick Button") INPUT(RightThumbstickButton, "Right Thumbstick Button")
INPUT(ButtonHome, "Button Home") INPUT(ButtonOptions, "Button Options")
NSString *const GCProductCategoryXboxOne = @"Xbox One", *const GCProductCategoryDualShock4 = @"DualShock 4", *const GCProductCategoryDualSense = @"DualSense", *const GCProductCategoryMFi = @"MFi", *const GCProductCategoryKeyboard = @"Keyboard", *const GCProductCategoryMouse = @"Mouse";

// === Elements ===
@interface GCControllerElement : NSObject
@property(nonatomic, weak) GCControllerElement *collection; @property(nonatomic, readonly) BOOL isAnalog; @property(nonatomic) BOOL isBoundToSystemGesture; @property(nonatomic) NSInteger preferredSystemGestureState;
@property(nonatomic, copy) NSString *localizedName, *sfSymbolsName;
@end
@implementation GCControllerElement
- (BOOL)isAnalog { return NO; } - (NSString *)unmappedLocalizedName { return self.localizedName; } - (NSString *)unmappedSfSymbolsName { return self.sfSymbolsName; } - (NSSet *)aliases { return self.localizedName ? [NSSet setWithObject:self.localizedName] : [NSSet set]; }
@end

@interface GCControllerButtonInput : GCControllerElement
@property(nonatomic, copy) void (^valueChangedHandler)(GCControllerButtonInput *, float, BOOL); @property(nonatomic, copy) void (^pressedChangedHandler)(GCControllerButtonInput *, float, BOOL); @property(nonatomic, copy) void (^touchedChangedHandler)(GCControllerButtonInput *, float, BOOL, BOOL);
@property(nonatomic) float value; @property(nonatomic, readonly) BOOL isPressed, isTouched; @property(nonatomic) BOOL isTrigger;
@end
@implementation GCControllerButtonInput
+ (instancetype)named:(NSString *)n symbol:(NSString *)s { GCControllerButtonInput *b = [self new]; b.localizedName = n; b.sfSymbolsName = s; return b; }
- (BOOL)isPressed { return _value > (_isTrigger ? 0.1f : 0); } - (BOOL)isTouched { return self.isPressed; } - (BOOL)isAnalog { return _isTrigger; }
// Returns whether it's different from before.
- (BOOL)change:(float)v {
	if (v == _value) return NO;
	BOOL was = self.isPressed; _value = v; BOOL is = self.isPressed;
	if (_valueChangedHandler) _valueChangedHandler(self, v, is);
	if (is != was && _pressedChangedHandler) _pressedChangedHandler(self, v, is);
	return YES;
}
@end

@interface GCControllerAxisInput : GCControllerElement
@property(nonatomic, copy) void (^valueChangedHandler)(GCControllerAxisInput *, float); @property(nonatomic) float value;
@end
@implementation GCControllerAxisInput
- (BOOL)isAnalog { return YES; }
- (BOOL)change:(float)v { if (v == _value) return NO; _value = v; if (_valueChangedHandler) _valueChangedHandler(self, v); return YES; }
@end

@interface GCControllerDirectionPad : GCControllerElement
@property(nonatomic, copy) void (^valueChangedHandler)(GCControllerDirectionPad *, float, float); @property(nonatomic, readonly) GCControllerAxisInput *xAxis, *yAxis; @property(nonatomic, readonly) GCControllerButtonInput *up, *down, *left, *right;
@end
@implementation GCControllerDirectionPad
- (instancetype)init {
	if ((self = [super init])) {
		_xAxis = [GCControllerAxisInput new]; _yAxis = [GCControllerAxisInput new]; _up = [GCControllerButtonInput new]; _down = [GCControllerButtonInput new]; _left = [GCControllerButtonInput new]; _right = [GCControllerButtonInput new];
		for (GCControllerElement *e in @[_xAxis, _yAxis, _up, _down, _left, _right]) e.collection = self;
	}
	return self;
}
+ (instancetype)named:(NSString *)n symbol:(NSString *)s {
	GCControllerDirectionPad *d = [self new]; d.localizedName = n; d.sfSymbolsName = s;
	d.up.localizedName = [n stringByAppendingString:@" Up"]; d.down.localizedName = [n stringByAppendingString:@" Down"]; d.left.localizedName = [n stringByAppendingString:@" Left"]; d.right.localizedName = [n stringByAppendingString:@" Right"];
	NSString *base = [s hasPrefix:@"dpad"] ? @"dpad" : s; d.up.sfSymbolsName = [base stringByAppendingString:@".up.fill"]; d.down.sfSymbolsName = [base stringByAppendingString:@".down.fill"]; d.left.sfSymbolsName = [base stringByAppendingString:@".left.fill"]; d.right.sfSymbolsName = [base stringByAppendingString:@".right.fill"];
	return d;
}
- (BOOL)isAnalog { return YES; }
- (BOOL)changeX:(float)x y:(float)y {
	if (x == _xAxis.value && y == _yAxis.value) return NO;
	[_xAxis change:x]; [_yAxis change:y]; [_left change:x < 0 ? -x : 0]; [_right change:x > 0 ? x : 0]; [_up change:y > 0 ? y : 0]; [_down change:y < 0 ? -y : 0];
	if (_valueChangedHandler) _valueChangedHandler(self, x, y);
	return YES;
}
- (void)setValueForXAxis:(float)x yAxis:(float)y { [self changeX:x y:y]; }
@end

// === Profiles ===
@interface GCPhysicalInputProfile : NSObject
@property(nonatomic, weak) id device, controller; @property(nonatomic) double lastEventTimestamp; @property(nonatomic, copy) void (^valueDidChangeHandler)(GCPhysicalInputProfile *, GCControllerElement *);
@property(nonatomic, readonly) NSDictionary *elements, *buttons, *axes, *dpads;
@end
@implementation GCPhysicalInputProfile
- (NSDictionary *)elements { return @{}; } - (BOOL)hasRemappedElements { return NO; } - (id)objectForKeyedSubscript:(NSString *)k { return self.elements[k]; } - (NSSet *)allElements { return [NSSet setWithArray:self.elements.allValues]; }
- (NSDictionary *)ofClass:(Class)c { NSMutableDictionary *r = [NSMutableDictionary new]; NSDictionary *all = self.elements; for (NSString *k in all) if ([all[k] isKindOfClass:c]) r[k] = all[k]; return r; }
- (NSDictionary *)buttons { return [self ofClass:[GCControllerButtonInput class]]; } - (NSDictionary *)axes { return [self ofClass:[GCControllerAxisInput class]]; } - (NSDictionary *)dpads { return [self ofClass:[GCControllerDirectionPad class]]; }
- (NSSet *)allButtons { return [NSSet setWithArray:self.buttons.allValues]; } - (NSSet *)allAxes { return [NSSet setWithArray:self.axes.allValues]; } - (NSSet *)allDpads { return [NSSet setWithArray:self.dpads.allValues]; }
@end

// All three kinds of controllers have the same elements here.
#define ELEMENTS @property(nonatomic, readonly) GCControllerDirectionPad *dpad, *leftThumbstick, *rightThumbstick; @property(nonatomic, readonly) GCControllerButtonInput *buttonA, *buttonB, *buttonX, *buttonY, *leftShoulder, *rightShoulder, *leftTrigger, *rightTrigger, *leftThumbstickButton, *rightThumbstickButton, *buttonMenu, *buttonOptions, *buttonHome;
@interface GCExtendedGamepad : GCPhysicalInputProfile
@property(nonatomic, copy) void (^valueChangedHandler)(GCExtendedGamepad *, GCControllerElement *);
ELEMENTS
@end
@implementation GCExtendedGamepad
- (instancetype)init {
	if ((self = [super init])) {
		_dpad = [GCControllerDirectionPad named:@"Direction Pad" symbol:@"dpad.fill"]; _leftThumbstick = [GCControllerDirectionPad named:@"Left Thumbstick" symbol:@"l.joystick"]; _rightThumbstick = [GCControllerDirectionPad named:@"Right Thumbstick" symbol:@"r.joystick"];
#define BUTTON(p, n, s) _##p = [GCControllerButtonInput named:@n symbol:@s];
		BUTTON(buttonA, "A Button", "a.circle") BUTTON(buttonB, "B Button", "b.circle") BUTTON(buttonX, "X Button", "x.circle") BUTTON(buttonY, "Y Button", "y.circle") BUTTON(leftShoulder, "Left Shoulder", "lb.rectangle.roundedbottom") BUTTON(rightShoulder, "Right Shoulder", "rb.rectangle.roundedbottom")
		BUTTON(leftTrigger, "Left Trigger", "lt.rectangle.roundedtop") BUTTON(rightTrigger, "Right Trigger", "rt.rectangle.roundedtop") BUTTON(leftThumbstickButton, "Left Thumbstick Button", "l.joystick.down") BUTTON(rightThumbstickButton, "Right Thumbstick Button", "r.joystick.down")
		BUTTON(buttonMenu, "Menu Button", "line.horizontal.3.circle") BUTTON(buttonOptions, "Options Button", "rectangle.fill.on.rectangle.fill.circle") BUTTON(buttonHome, "Home Button", "logo.xbox")
		_leftTrigger.isTrigger = _rightTrigger.isTrigger = YES;
	}
	return self;
}
- (NSDictionary *)elements {
	return @{GCInputButtonA: _buttonA, GCInputButtonB: _buttonB, GCInputButtonX: _buttonX, GCInputButtonY: _buttonY, GCInputDirectionPad: _dpad, GCInputLeftThumbstick: _leftThumbstick, GCInputRightThumbstick: _rightThumbstick, GCInputLeftShoulder: _leftShoulder, GCInputRightShoulder: _rightShoulder,
		GCInputLeftTrigger: _leftTrigger, GCInputRightTrigger: _rightTrigger, GCInputLeftThumbstickButton: _leftThumbstickButton, GCInputRightThumbstickButton: _rightThumbstickButton, GCInputButtonHome: _buttonHome, GCInputButtonOptions: _buttonOptions, @"Button Menu": _buttonMenu};
}
- (void)changed:(GCControllerElement *)e { self.lastEventTimestamp = CACurrentMediaTime(); if (_valueChangedHandler) _valueChangedHandler(self, e); if (self.valueDidChangeHandler) self.valueDidChangeHandler(self, e); }
- (void)update:(const IPControllerState *)s {
	struct { GCControllerDirectionPad *pad; float x, y; } pads[] = {{_leftThumbstick, s->axes[AXIS_LX], s->axes[AXIS_LY]}, {_rightThumbstick, s->axes[AXIS_RX], s->axes[AXIS_RY]}, {_dpad, !!(s->buttons & 1 << BUTTON_RIGHT) - !!(s->buttons & 1 << BUTTON_LEFT), !!(s->buttons & 1 << BUTTON_UP) - !!(s->buttons & 1 << BUTTON_DOWN)}};
	for (int i = 0; i < 3; i++) if ([pads[i].pad changeX:pads[i].x y:pads[i].y]) [self changed:pads[i].pad];
	if ([_leftTrigger change:s->axes[AXIS_LT]]) [self changed:_leftTrigger];
	if ([_rightTrigger change:s->axes[AXIS_RT]]) [self changed:_rightTrigger];
	GCControllerButtonInput *b[] = {_buttonA, _buttonB, _buttonX, _buttonY, _leftShoulder, _rightShoulder, _leftThumbstickButton, _rightThumbstickButton, _buttonMenu, _buttonOptions, _buttonHome};
	for (int i = 0; i < 11; i++) if ([b[i] change:!!(s->buttons & 1u << i)]) [self changed:b[i]];
}
- (id)saveSnapshot { return self; } - (id)capture { return self; }
@end
@interface GCGamepad : GCExtendedGamepad @end
@implementation GCGamepad @end
// Only for the remote of an Apple TV
@interface GCMicroGamepad : GCPhysicalInputProfile @end
@implementation GCMicroGamepad @end
@interface GCMotion : NSObject @end
@implementation GCMotion @end

@interface GCColor : NSObject
@property(nonatomic) float red, green, blue;
@end
@implementation GCColor
- (instancetype)initWithRed:(float)r green:(float)g blue:(float)b { if ((self = [super init])) { _red = r; _green = g; _blue = b; } return self; } - (id)copyWithZone:(void *)z { return self; }
@end

// === Controllers ===
void _ipain_uses_controllers(void);
static NSMutableArray *controllers; static GCController *current;
@implementation GCController { GCExtendedGamepad *_pad; NSInteger _player; }
@synthesize handlerQueue = _handlerQueue, controllerPausedHandler = _controllerPausedHandler;
+ (NSArray *)controllers { _ipain_uses_controllers(); return controllers ? [controllers copy] : @[]; } + (GCController *)current { return current; }
+ (BOOL)shouldMonitorBackgroundEvents { return NO; } + (void)setShouldMonitorBackgroundEvents:(BOOL)b {} + (BOOL)supportsHIDDevice:(void *)d { return YES; }
+ (void)startWirelessControllerDiscoveryWithCompletionHandler:(void (^)(void))b { if (b) dispatch_async(MAINQ, b); } + (void)stopWirelessControllerDiscovery {}
- (instancetype)init { if ((self = [super init])) { _pad = [GCGamepad new]; _pad.device = _pad.controller = self; _player = -1; } return self; }
- (NSString *)vendorName { return @"Xbox Wireless Controller"; } - (NSString *)productCategory { return GCProductCategoryXboxOne; } - (BOOL)isAttachedToDevice { return NO; } - (BOOL)isSnapshot { return NO; }
- (NSInteger)playerIndex { return _player; } - (void)setPlayerIndex:(NSInteger)i { _player = i; }
- (id)extendedGamepad { return _pad; } - (id)gamepad { return _pad; } - (id)microGamepad { return nil; } - (id)physicalInputProfile { return _pad; } - (id)motion { return nil; } - (id)battery { return nil; } - (id)light { return nil; } - (id)haptics { return nil; } - (id)input { return nil; } - (id)capture { return self; }
- (void)update:(const IPControllerState *)s {
	BOOL was = _pad.buttonMenu.isPressed; [_pad update:s];
	if (!was && _pad.buttonMenu.isPressed && _controllerPausedHandler) _controllerPausedHandler(self);
}
@end

// Called by the emulator if anything has changed.
void __ipain_controller_changed(const IPControllerState *s) {
	NSNotificationCenter *n = [NSNotificationCenter defaultCenter];
	if (s->is_connected && !current) {
		// It's the same one if it comes back.
		static GCController *only; if (!only) only = [GCController new];
		if (!controllers) controllers = [NSMutableArray new];
		current = only; [controllers addObject:only];
		[n postNotificationName:GCControllerDidConnectNotification object:only]; [n postNotificationName:GCControllerDidBecomeCurrentNotification object:only];
	}
	if (!current) return;
	[current update:s];
	if (!s->is_connected) {
		GCController *old = current; current = nil; [controllers removeAllObjects];
		[n postNotificationName:GCControllerDidStopBeingCurrentNotification object:old]; [n postNotificationName:GCControllerDidDisconnectNotification object:old];
	}
}

// Keys are for the controller, and the mouse is a finger.
@implementation GCKeyboard
+ (id)coalescedKeyboard { return nil; }
@end
@interface GCMouse : NSObject @end
@implementation GCMouse
+ (id)current { return nil; } + (NSArray *)mice { return @[]; }
@end
