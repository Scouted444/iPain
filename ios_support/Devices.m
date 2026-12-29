/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
// Things that game engines ask the device about: sound routes, controllers,
// motion, displays, the clipboard, fonts and the network.
#import "internal.h"
#import "devices.h"
Class object_getClass(id); Class class_getSuperclass(Class); void _ipain_missing_function(const char *);
#define LATER(...) dispatch_async(MAINQ, __VA_ARGS__)
extern NSString *const NSLocalizedDescriptionKey;

@implementation NSObject (IPMore)
+ (Class)superclass { return class_getSuperclass((Class)self); } - (Class)superclass { return class_getSuperclass(object_getClass(self)); }
// Nothing in here changes behind an app's back, except for what it does itself.
- (instancetype)self { return self; } - (void *)zone { return NULL; } + (void *)zone { return NULL; }
@end

// === Device ===
typedef struct { NSInteger majorVersion, minorVersion, patchVersion; } NSOperatingSystemVersion;
@implementation NSProcessInfo (IPMore)
- (NSOperatingSystemVersion)operatingSystemVersion { NSArray *p = [[UIDevice currentDevice].systemVersion componentsSeparatedByString:@"."]; NSInteger n[3] = {0}; for (NSUInteger i = 0; i < 3 && i < p.count; i++) n[i] = [p[i] integerValue]; return (NSOperatingSystemVersion){n[0], n[1], n[2]}; }
- (BOOL)isOperatingSystemAtLeastVersion:(NSOperatingSystemVersion)v { NSOperatingSystemVersion o = [self operatingSystemVersion]; if (o.majorVersion != v.majorVersion) return o.majorVersion > v.majorVersion; if (o.minorVersion != v.minorVersion) return o.minorVersion > v.minorVersion; return o.patchVersion >= v.patchVersion; }
- (NSString *)operatingSystemVersionString { return [@"Version " stringByAppendingString:[UIDevice currentDevice].systemVersion]; }
- (NSInteger)thermalState { return 0; } - (BOOL)isLowPowerModeEnabled { return NO; } - (BOOL)isiOSAppOnMac { return NO; } - (BOOL)isMacCatalystApp { return NO; }
@end
@implementation CADisplayLink (IPMore)
- (void)setPreferredFrameRateRange:(CAFrameRateRange)r { if ([self respondsToSelector:@selector(setPreferredFramesPerSecond:)]) [self setPreferredFramesPerSecond:(NSInteger)(r.preferred ?: r.maximum)]; } - (CAFrameRateRange)preferredFrameRateRange { return (CAFrameRateRange){30, 60, 60}; }
@end
@implementation UIResponder (IPMore)
- (void)setInputAccessoryView:(UIView *)v { objc_setAssociatedObject(self, @selector(inputAccessoryView), v, 1); } - (UIView *)inputAccessoryView { return objc_getAssociatedObject(self, @selector(inputAccessoryView)); } - (void)setInputView:(UIView *)v { objc_setAssociatedObject(self, @selector(inputView), v, 1); } - (UIView *)inputView { return objc_getAssociatedObject(self, @selector(inputView)); } - (void)reloadInputViews {}
@end
@implementation UIDevice (IPMore)
- (NSUUID *)identifierForVendor { NSUserDefaults *d = [NSUserDefaults standardUserDefaults]; NSString *s = [d objectForKey:@"_iPainVendorIdentifier"]; if (!s) { s = [NSUUID UUID].UUIDString; [d setObject:s forKey:@"_iPainVendorIdentifier"]; } return [[NSUUID alloc] initWithUUIDString:s]; }
- (BOOL)isProximityMonitoringEnabled { return NO; } - (void)setProximityMonitoringEnabled:(BOOL)e {} - (BOOL)proximityState { return NO; }
@end
@interface UIScreenMode : NSObject
@property(nonatomic) CGSize size;
@end
@implementation UIScreenMode
- (CGFloat)pixelAspectRatio { return 1; }
@end
@implementation UIScreen (IPMore)
- (CGFloat)brightness { return .7; } - (void)setBrightness:(CGFloat)b {} - (BOOL)wantsSoftwareDimming { return NO; } - (void)setWantsSoftwareDimming:(BOOL)b {} - (NSInteger)overscanCompensation { return 0; } - (void)setOverscanCompensation:(NSInteger)c {} - (UIEdgeInsets)overscanCompensationInsets { return UIEdgeInsetsMake(0, 0, 0, 0); }
- (CGPoint)convertPoint:(CGPoint)p toCoordinateSpace:(id)s { return p; } - (CGPoint)convertPoint:(CGPoint)p fromCoordinateSpace:(id)s { return p; } - (CGRect)convertRect:(CGRect)r toCoordinateSpace:(id)s { return r; } - (CGRect)convertRect:(CGRect)r fromCoordinateSpace:(id)s { return r; }
- (UIScreen *)mirroredScreen { return nil; } - (BOOL)isCaptured { return NO; } - (id)coordinateSpace { return self; } - (id)fixedCoordinateSpace { return self; } - (id)focusedView { return nil; } - (NSTimeInterval)calibratedLatency { return 0; } - (CGFloat)currentEDRHeadroom { return 1; } - (CGFloat)potentialEDRHeadroom { return 1; }
- (UIScreenMode *)currentMode { UIScreenMode *m = [UIScreenMode new]; m.size = self.nativeBounds.size; return m; } - (UIScreenMode *)preferredMode { return self.currentMode; } - (void)setCurrentMode:(id)m {} - (NSArray *)availableModes { return @[self.currentMode]; }
@end
@implementation UITouch (IPMore)
- (CGFloat)force { return 1; } - (CGFloat)maximumPossibleForce { return 1; } - (CGFloat)majorRadius { return 20; } - (CGFloat)majorRadiusTolerance { return 5; } - (CGFloat)altitudeAngle { return 1.57079632679; } - (CGFloat)azimuthAngleInView:(UIView *)v { return 0; } - (NSInteger)type { return 0; } - (NSUInteger)estimatedProperties { return 0; }
- (CGPoint)preciseLocationInView:(UIView *)v { return [self locationInView:v]; } - (CGPoint)precisePreviousLocationInView:(UIView *)v { return [self previousLocationInView:v]; }
@end
@implementation UITraitCollection
+ (UITraitCollection *)currentTraitCollection { static UITraitCollection *c; if (!c) c = [self new]; return c; }
- (NSInteger)userInterfaceStyle { return 1; } - (NSInteger)userInterfaceIdiom { return [UIDevice currentDevice].userInterfaceIdiom; } - (NSInteger)forceTouchCapability { return 1; } - (NSInteger)displayGamut { return 0; } - (CGFloat)displayScale { return [UIScreen mainScreen].scale; } - (NSInteger)layoutDirection { return 0; } - (NSInteger)accessibilityContrast { return 0; } - (NSString *)preferredContentSizeCategory { return @"UICTContentSizeCategoryL"; }
- (NSInteger)horizontalSizeClass { return self.userInterfaceIdiom ? 2 : 1; } - (NSInteger)verticalSizeClass { CGRect b = [UIScreen mainScreen].bounds; return self.userInterfaceIdiom || b.size.height > b.size.width ? 2 : 1; } - (BOOL)containsTraitsInCollection:(id)c { return NO; } - (BOOL)hasDifferentColorAppearanceComparedToTraitCollection:(id)c { return NO; }
@end

// === Sound ===
NSString *const IPSpeaker = @"Speaker";
@interface AVAudioSessionPortDescription : NSObject
@end
@implementation AVAudioSessionPortDescription
- (NSString *)portType { return IPSpeaker; } - (NSString *)portName { return IPSpeaker; } - (NSString *)UID { return IPSpeaker; } - (NSArray *)channels { return @[]; } - (NSArray *)dataSources { return nil; }
@end
@interface AVAudioSessionRouteDescription : NSObject
@end
@implementation AVAudioSessionRouteDescription
- (NSArray *)inputs { return @[]; } - (NSArray *)outputs { return @[[AVAudioSessionPortDescription new]]; }
@end
#define OKAY(...) { if (e) *e = nil; __VA_ARGS__; return YES; }
@implementation AVAudioSession (IPMore)
ASSOC(NSString *, _ip_category, _ip_setCategory)
- (NSString *)category { return [self _ip_category] ?: @"AVAudioSessionCategorySoloAmbient"; } - (NSString *)mode { return @"AVAudioSessionModeDefault"; } - (NSUInteger)categoryOptions { return 0; }
- (BOOL)setCategory:(NSString *)c withOptions:(NSUInteger)o error:(NSError **)e OKAY([self _ip_setCategory:c]) - (BOOL)setCategory:(NSString *)c mode:(NSString *)m options:(NSUInteger)o error:(NSError **)e OKAY([self _ip_setCategory:c]) - (BOOL)setCategory:(NSString *)c mode:(NSString *)m routeSharingPolicy:(NSUInteger)p options:(NSUInteger)o error:(NSError **)e OKAY([self _ip_setCategory:c])
- (BOOL)setMode:(NSString *)m error:(NSError **)e OKAY() - (BOOL)setActive:(BOOL)a withOptions:(NSUInteger)o error:(NSError **)e OKAY() - (BOOL)setPreferredSampleRate:(double)r error:(NSError **)e OKAY() - (BOOL)setPreferredIOBufferDuration:(double)d error:(NSError **)e OKAY() - (BOOL)setPreferredInput:(id)i error:(NSError **)e OKAY() - (BOOL)overrideOutputAudioPort:(NSUInteger)p error:(NSError **)e OKAY() - (BOOL)setPreferredOutputNumberOfChannels:(NSInteger)n error:(NSError **)e OKAY() - (BOOL)setPreferredInputNumberOfChannels:(NSInteger)n error:(NSError **)e OKAY()
- (double)sampleRate { return 44100; } - (double)preferredSampleRate { return 44100; } - (double)IOBufferDuration { return .023; } - (double)preferredIOBufferDuration { return .023; } - (double)outputLatency { return .01; } - (double)inputLatency { return 0; } - (float)outputVolume { return 1; } - (NSInteger)outputNumberOfChannels { return 2; } - (NSInteger)maximumOutputNumberOfChannels { return 2; } - (NSInteger)inputNumberOfChannels { return 0; } - (NSInteger)maximumInputNumberOfChannels { return 0; }
- (BOOL)isOtherAudioPlaying { return NO; } - (BOOL)secondaryAudioShouldBeSilencedHint { return NO; } - (BOOL)isInputAvailable { return NO; } - (NSArray *)availableInputs { return @[]; } - (id)preferredInput { return nil; } - (AVAudioSessionRouteDescription *)currentRoute { return [AVAudioSessionRouteDescription new]; } - (NSUInteger)recordPermission { return 'deny'; } - (void)requestRecordPermission:(void (^)(BOOL))b { LATER(^{ b(NO); }); }
@end

// === Input ===
@implementation GCController
+ (NSArray *)controllers { return @[]; } + (void)startWirelessControllerDiscoveryWithCompletionHandler:(void (^)(void))b {} + (void)stopWirelessControllerDiscovery {} + (id)current { return nil; } + (void)setShouldMonitorBackgroundEvents:(BOOL)b {}
@end
@implementation GCKeyboard
+ (id)coalescedKeyboard { return nil; }
@end
@implementation GCMouse
+ (id)current { return nil; } + (NSArray *)mice { return @[]; }
@end
@implementation CMMotionManager (IPMore)
- (void)setAccelerometerUpdateInterval:(double)t {} - (void)setGyroUpdateInterval:(double)t {} - (void)setDeviceMotionUpdateInterval:(double)t {} - (void)setMagnetometerUpdateInterval:(double)t {} - (double)accelerometerUpdateInterval { return .1; } - (double)gyroUpdateInterval { return .1; } - (double)deviceMotionUpdateInterval { return .1; }
- (BOOL)isAccelerometerActive { return NO; } - (BOOL)isGyroActive { return NO; } - (BOOL)isDeviceMotionActive { return NO; } - (BOOL)isMagnetometerActive { return NO; } - (BOOL)isMagnetometerAvailable { return NO; } - (id)accelerometerData { return nil; } - (id)gyroData { return nil; } - (id)deviceMotion { return nil; } - (id)magnetometerData { return nil; }
- (void)startAccelerometerUpdates {} - (void)startGyroUpdates {} - (void)startDeviceMotionUpdates {} - (void)startMagnetometerUpdates {} - (void)startDeviceMotionUpdatesUsingReferenceFrame:(NSUInteger)f {} - (void)startAccelerometerUpdatesToQueue:(id)q withHandler:(id)b {} - (void)startGyroUpdatesToQueue:(id)q withHandler:(id)b {} - (void)startDeviceMotionUpdatesToQueue:(id)q withHandler:(id)b {}
- (void)stopAccelerometerUpdates {} - (void)stopGyroUpdates {} - (void)stopDeviceMotionUpdates {} - (void)stopMagnetometerUpdates {}
@end
@implementation UIKeyCommand
+ (UIKeyCommand *)keyCommandWithInput:(NSString *)i modifierFlags:(NSInteger)f action:(SEL)a { UIKeyCommand *k = [self new]; k->_input = i; k->_modifierFlags = f; k->_action = a; return k; }
- (void)setWantsPriorityOverSystemBehavior:(BOOL)b {} - (BOOL)wantsPriorityOverSystemBehavior { return NO; }
@end
@implementation UITextInputMode
+ (NSArray *)activeInputModes { return @[[self new]]; } + (id)currentInputMode { return [self new]; } - (NSString *)primaryLanguage { return @"en-US"; }
@end
@implementation UIToolbar
- (void)setItems:(NSArray *)i animated:(BOOL)a { self.items = i; } - (void)setBarStyle:(NSInteger)s {} - (void)setTranslucent:(BOOL)b {} - (void)setBarTintColor:(UIColor *)c {}
@end
@implementation UIPasteboard (IPMore)
+ (UIPasteboard *)generalPasteboard { static UIPasteboard *p; if (!p) p = [self new]; return p; }
ASSOC(NSString *, string, setString) - (BOOL)hasStrings { return self.string != nil; } - (NSArray *)strings { return self.string ? @[self.string] : @[]; } - (id)image { return nil; } - (NSInteger)changeCount { return 0; }
@end

// === Views ===
@implementation NSString (IPDrawing)
- (CGSize)sizeWithAttributes:(NSDictionary *)a { return [self sizeWithFont:a[@"NSFont"] ?: [UIFont systemFontOfSize:12]]; }
@end
@implementation UIView (IPDevices)
- (CGFloat)contentScaleFactor { NSNumber *n = objc_getAssociatedObject(self, @selector(contentScaleFactor)); return n ? n.doubleValue : [UIScreen mainScreen].scale; }
- (void)setContentScaleFactor:(CGFloat)f { objc_setAssociatedObject(self, @selector(contentScaleFactor), [NSNumber numberWithDouble:f], 1); self.layer.contentsScale = f; }
- (void)setAccessibilityIdentifier:(NSString *)s { objc_setAssociatedObject(self, @selector(accessibilityIdentifier), [s copy], 1); } - (NSString *)accessibilityIdentifier { return objc_getAssociatedObject(self, @selector(accessibilityIdentifier)); }
- (UIView *)snapshotViewAfterScreenUpdates:(BOOL)b { return [[UIView alloc] initWithFrame:self.bounds]; } - (UITraitCollection *)traitCollection { return [UITraitCollection currentTraitCollection]; }
@end
@implementation UIViewController (IPDevices)
- (void)setNeedsUpdateOfScreenEdgesDeferringSystemGestures {} - (void)setNeedsUpdateOfHomeIndicatorAutoHidden {} - (void)setNeedsUpdateOfSupportedInterfaceOrientations {} + (void)attemptRotationToDeviceOrientation {} - (UITraitCollection *)traitCollection { return [UITraitCollection currentTraitCollection]; } - (BOOL)isBeingPresented { return NO; } - (BOOL)isBeingDismissed { return NO; } - (BOOL)isMovingToParentViewController { return NO; } - (BOOL)isMovingFromParentViewController { return NO; }
@end

// === Collections, strings and files ===
@implementation NSMapTable { NSMutableDictionary *_objects, *_keys; }
+ (instancetype)mapTableWithKeyOptions:(NSUInteger)k valueOptions:(NSUInteger)v { return [self new]; } + (instancetype)strongToStrongObjectsMapTable { return [self new]; } + (instancetype)weakToStrongObjectsMapTable { return [self new]; } + (instancetype)strongToWeakObjectsMapTable { return [self new]; } + (instancetype)weakToWeakObjectsMapTable { return [self new]; } - (instancetype)initWithKeyOptions:(NSUInteger)k valueOptions:(NSUInteger)v capacity:(NSUInteger)c { return [self init]; }
- (instancetype)init { if ((self = [super init])) { _objects = [NSMutableDictionary dictionary]; _keys = [NSMutableDictionary dictionary]; } return self; }
static NSNumber *address(id k) { return [NSNumber numberWithUnsignedLong:(unsigned long)(__bridge void *)k]; }
- (id)objectForKey:(id)k { return k ? _objects[address(k)] : nil; } - (void)setObject:(id)o forKey:(id)k { if (!k) return; if (!o) { [self removeObjectForKey:k]; return; } _objects[address(k)] = o; _keys[address(k)] = k; } - (void)removeObjectForKey:(id)k { if (!k) return; [_objects removeObjectForKey:address(k)]; [_keys removeObjectForKey:address(k)]; } - (void)removeAllObjects { [_objects removeAllObjects]; [_keys removeAllObjects]; }
- (NSUInteger)count { return _objects.count; } - (id)keyEnumerator { return [[_keys allValues] objectEnumerator]; } - (id)objectEnumerator { return [[_objects allValues] objectEnumerator]; } - (NSUInteger)countByEnumeratingWithState:(NSFastEnumerationState *)s objects:(id __unsafe_unretained *)b count:(NSUInteger)n { return [[_keys allValues] countByEnumeratingWithState:s objects:b count:n]; }
@end
@implementation NSString (IPDevices)
- (NSString *)precomposedStringWithCanonicalMapping { return self; } - (NSString *)precomposedStringWithCompatibilityMapping { return self; } - (NSString *)decomposedStringWithCanonicalMapping { return self; }
- (NSString *)stringByReplacingCharactersInRange:(NSRange)r withString:(NSString *)s { return [[[self substringWithRange:NSMakeRange(0, r.location)] stringByAppendingString:s] stringByAppendingString:[self substringFromIndex:r.location + r.length]]; }
- (instancetype)initWithBytesNoCopy:(void *)b length:(NSUInteger)n encoding:(NSUInteger)e freeWhenDone:(BOOL)f { self = [self initWithBytes:b length:n encoding:e]; if (f) free(b); return self; }
- (void)enumerateSubstringsInRange:(NSRange)r options:(NSUInteger)o usingBlock:(void (^)(NSString *, NSRange, NSRange, BOOL *))b { BOOL stop = NO; for (NSUInteger i = r.location; i < r.location + r.length && !stop;) { unsigned c = [self characterAtIndex:i]; NSUInteger n = c >= 0xd800 && c < 0xdc00 && i + 1 < self.length ? 2 : 1; NSRange x = NSMakeRange(i, n); b([self substringWithRange:x], x, x, &stop); i += n; } }
@end
@implementation NSData (IPDevices)
+ (instancetype)dataWithContentsOfFile:(NSString *)p options:(NSUInteger)o error:(NSError **)e { NSData *d = [self dataWithContentsOfFile:p]; if (!d && e) *e = [NSError errorWithDomain:@"NSCocoaErrorDomain" code:260 userInfo:nil]; return d; }
- (instancetype)initWithBytesNoCopy:(void *)b length:(NSUInteger)n deallocator:(void (^)(void *, NSUInteger))f { NSData *d = [NSData dataWithBytes:b length:n]; if (f) f(b, n); return (id)d; }
- (void)enumerateByteRangesUsingBlock:(void (^)(const void *, NSRange, BOOL *))b { BOOL stop = NO; if (self.length) b(self.bytes, NSMakeRange(0, self.length), &stop); }
@end
@implementation NSFileManager (IPDevices)
- (BOOL)createSymbolicLinkAtPath:(NSString *)a withDestinationPath:(NSString *)b error:(NSError **)e { if (e) *e = [NSError errorWithDomain:@"NSCocoaErrorDomain" code:512 userInfo:nil]; return NO; }
@end

// === Network. There's none for now, and apps get told so. ===
@implementation NSURLResponse
- (NSURL *)URL { return _URL; } - (long long)expectedContentLength { return -1; } - (NSString *)MIMEType { return nil; } - (NSString *)suggestedFilename { return [_URL.path lastPathComponent]; } - (NSString *)textEncodingName { return nil; }
@end
@implementation NSHTTPURLResponse
- (NSInteger)statusCode { return 0; } - (NSDictionary *)allHeaderFields { return @{}; } + (NSString *)localizedStringForStatusCode:(NSInteger)c { return @""; }
@end
@implementation NSURLCredential
+ (id)credentialForTrust:(void *)t { return [self new]; }
@end
@implementation NSURLSessionConfiguration
+ (instancetype)defaultSessionConfiguration { return [self new]; } + (instancetype)ephemeralSessionConfiguration { return [self new]; } + (instancetype)backgroundSessionConfigurationWithIdentifier:(NSString *)i { return [self new]; } - (id)copyWithZone:(void *)z { return self; }
@end
@implementation NSURLSessionTask { @public NSURLSession *_session; void (^_done)(id, NSURLResponse *, NSError *); }
// A task is its own copy, so that it can be the key of a dictionary.
- (id)copyWithZone:(void *)z { return self; }
- (void)resume {
	if (self.state) return; self.state = 1;
	LATER(^{
		if (self.state != 1) return; NSString *u = [[self.originalRequest URL] absoluteString] ?: @""; self.state = 3; self.error = [NSError errorWithDomain:@"NSURLErrorDomain" code:-1009 userInfo:@{NSLocalizedDescriptionKey: @"The Internet connection appears to be offline.", @"NSErrorFailingURLStringKey": u}];
		if (self->_done) { self->_done(nil, nil, self.error); return; } id d = self->_session.delegate; if ([d respondsToSelector:@selector(URLSession:task:didCompleteWithError:)]) [d URLSession:self->_session task:self didCompleteWithError:self.error];
	});
}
- (void)cancel { self.state = 2; } - (void)suspend {} - (NSURLRequest *)currentRequest { return self.originalRequest; } - (long long)countOfBytesReceived { return 0; } - (long long)countOfBytesSent { return 0; } - (long long)countOfBytesExpectedToReceive { return -1; } - (long long)countOfBytesExpectedToSend { return -1; }
@end
@implementation NSURLSession
+ (NSURLSession *)sessionWithConfiguration:(NSURLSessionConfiguration *)c delegate:(id)d delegateQueue:(id)q { NSURLSession *s = [self new]; s.configuration = c; s.delegate = d; s.delegateQueue = q; return s; } + (NSURLSession *)sessionWithConfiguration:(NSURLSessionConfiguration *)c { return [self sessionWithConfiguration:c delegate:nil delegateQueue:nil]; } + (NSURLSession *)sharedSession { static NSURLSession *s; if (!s) s = [self sessionWithConfiguration:nil]; return s; }
- (NSURLSessionTask *)_ip_task:(NSURLRequest *)r done:(id)b { static NSUInteger number; NSURLSessionTask *t = [NSURLSessionTask new]; t.originalRequest = r; t.taskIdentifier = ++number; t->_session = self; t->_done = b; return t; }
#define TASK(kind) - (NSURLSessionTask *)kind##TaskWithRequest:(NSURLRequest *)r { return [self _ip_task:r done:nil]; } - (NSURLSessionTask *)kind##TaskWithRequest:(NSURLRequest *)r completionHandler:(id)b { return [self _ip_task:r done:b]; } - (NSURLSessionTask *)kind##TaskWithURL:(NSURL *)u { return [self _ip_task:[NSURLRequest requestWithURL:u] done:nil]; } - (NSURLSessionTask *)kind##TaskWithURL:(NSURL *)u completionHandler:(id)b { return [self _ip_task:[NSURLRequest requestWithURL:u] done:b]; }
TASK(data) TASK(download)
- (NSURLSessionTask *)uploadTaskWithRequest:(NSURLRequest *)r fromData:(NSData *)d { return [self _ip_task:r done:nil]; } - (NSURLSessionTask *)uploadTaskWithRequest:(NSURLRequest *)r fromData:(NSData *)d completionHandler:(id)b { return [self _ip_task:r done:b]; } - (NSURLSessionTask *)uploadTaskWithStreamedRequest:(NSURLRequest *)r { return [self _ip_task:r done:nil]; }
- (void)invalidateAndCancel {} - (void)finishTasksAndInvalidate {} - (void)getAllTasksWithCompletionHandler:(void (^)(NSArray *))b { LATER(^{ b(@[]); }); } - (void)getTasksWithCompletionHandler:(void (^)(NSArray *, NSArray *, NSArray *))b { LATER(^{ b(@[], @[], @[]); }); }
@end

// === Videos. They fail to load, which apps have to expect. ===
@implementation AVURLAsset
+ (instancetype)URLAssetWithURL:(NSURL *)u options:(NSDictionary *)o { AVURLAsset *a = [self new]; a->_URL = u; return a; } + (instancetype)assetWithURL:(NSURL *)u { return [self URLAssetWithURL:u options:nil]; } - (instancetype)initWithURL:(NSURL *)u options:(NSDictionary *)o { return [AVURLAsset URLAssetWithURL:u options:o]; }
- (void)loadValuesAsynchronouslyForKeys:(NSArray *)k completionHandler:(void (^)(void))b { LATER(^{ b(); }); } - (NSInteger)statusOfValueForKey:(NSString *)k error:(NSError **)e { if (e) *e = [NSError errorWithDomain:@"AVFoundationErrorDomain" code:-11828 userInfo:nil]; return 3; } - (NSArray *)tracksWithMediaType:(NSString *)t { return @[]; } - (NSArray *)tracks { return @[]; } - (BOOL)isPlayable { return NO; } - (id)resourceLoader { return nil; }
@end
@implementation AVPlayerItem
+ (instancetype)playerItemWithAsset:(id)a { return [self new]; } + (instancetype)playerItemWithURL:(NSURL *)u { return [self new]; } - (NSInteger)status { return 2; } - (NSError *)error { return [NSError errorWithDomain:@"AVFoundationErrorDomain" code:-11828 userInfo:nil]; } - (void)addOutput:(id)o {} - (void)setAudioMix:(id)m {} - (id)audioMix { return nil; } - (void)seekToTime:(struct { long long a, b, c; })t {}
@end
@implementation AVPlayer
+ (instancetype)playerWithPlayerItem:(id)i { return [self new]; } + (instancetype)playerWithURL:(NSURL *)u { return [self new]; } - (void)play {} - (void)pause {} - (float)rate { return 0; } - (void)setRate:(float)r {} - (id)currentItem { return nil; } - (NSInteger)status { return 2; } - (void)replaceCurrentItemWithPlayerItem:(id)i {} - (void)setAllowsExternalPlayback:(BOOL)b {} - (void)setVolume:(float)v {} - (void)setMuted:(BOOL)b {}
@end
@implementation AVPlayerLayer
+ (instancetype)playerLayerWithPlayer:(id)p { return [self new]; }
@end
@implementation AVPlayerViewController
@end
@implementation AVAssetReader
+ (instancetype)assetReaderWithAsset:(id)a error:(NSError **)e { if (e) *e = [NSError errorWithDomain:@"AVFoundationErrorDomain" code:-11828 userInfo:nil]; return nil; } - (instancetype)initWithAsset:(id)a error:(NSError **)e { return [AVAssetReader assetReaderWithAsset:a error:e]; }
@end
@implementation AVAssetReaderTrackOutput
@end
@implementation AVMutableAudioMix
+ (instancetype)audioMix { return [self new]; } - (void)setInputParameters:(NSArray *)a {}
@end
@implementation AVMutableAudioMixInputParameters
+ (instancetype)audioMixInputParameters { return [self new]; } - (void)setVolume:(float)v atTime:(struct { long long a, b, c; })t {} - (void)setTrackID:(int)i {}
@end
@implementation NSInputStream
+ (instancetype)inputStreamWithData:(NSData *)d { return [self new]; } + (instancetype)inputStreamWithFileAtPath:(NSString *)p { return [self new]; } - (void)open {} - (void)close {} - (BOOL)hasBytesAvailable { return NO; } - (NSInteger)read:(unsigned char *)b maxLength:(NSUInteger)n { return 0; }
@end
