/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
// Declarations for Devices.m
#pragma once
@interface NSURLRequest : NSObject
+ (instancetype)requestWithURL:(NSURL *)u; - (NSURL *)URL;
@end
@interface NSUUID (IPString)
- (instancetype)initWithUUIDString:(NSString *)s;
@end
@interface UIScreen (IPNative)
- (CGRect)nativeBounds;
@end
@interface AVAudioSession : NSObject
@end
@interface CMMotionManager : NSObject
@end
@interface UITouch (IPPrevious)
- (CGPoint)previousLocationInView:(UIView *)v;
@end
@interface UIPasteboard : NSObject
@property(nonatomic, copy) NSString *string;
@end
@interface UITraitCollection : NSObject
@end
@interface GCController : NSObject
@property(nonatomic) void *handlerQueue; @property(nonatomic, copy) void (^controllerPausedHandler)(GCController *);
@end
@interface GCKeyboard : NSObject
@end
@interface UIKeyCommand : NSObject
@property(nonatomic, readonly) NSString *input; @property(nonatomic, readonly) NSInteger modifierFlags; @property(nonatomic, readonly) SEL action;
@end
@interface UITextInputMode : NSObject
@end
@interface UIToolbar : UIView
@property(nonatomic, copy) NSArray *items;
@end
@interface NSMapTable : NSObject
- (void)removeObjectForKey:(id)k;
@end
@interface NSArray (IPEnumerator)
- (id)objectEnumerator;
@end
@interface NSURLResponse : NSObject { NSURL *_URL; }
@end
@interface NSHTTPURLResponse : NSURLResponse
@end
@interface NSURLCredential : NSObject
@end
@interface NSURLSessionConfiguration : NSObject
@property(nonatomic) double timeoutIntervalForRequest, timeoutIntervalForResource; @property(nonatomic) NSUInteger requestCachePolicy; @property(nonatomic) NSInteger HTTPMaximumConnectionsPerHost; @property(nonatomic, copy) NSDictionary *HTTPAdditionalHeaders; @property(nonatomic) BOOL allowsCellularAccess, waitsForConnectivity, HTTPShouldUsePipelining, HTTPShouldSetCookies, sessionSendsLaunchEvents, discretionary; @property(nonatomic, retain) id URLCache, HTTPCookieStorage, URLCredentialStorage; @property(nonatomic) NSUInteger HTTPCookieAcceptPolicy, networkServiceType;
@end
@interface NSURLSession : NSObject
@property(nonatomic, retain) id delegate, delegateQueue; @property(nonatomic, retain) NSURLSessionConfiguration *configuration; @property(nonatomic, copy) NSString *sessionDescription;
@end
@interface NSURLSessionTask : NSObject
@property(nonatomic) NSInteger state; @property(nonatomic) NSUInteger taskIdentifier; @property(nonatomic, retain) NSURLRequest *originalRequest; @property(nonatomic, retain) NSError *error; @property(nonatomic, retain) NSURLResponse *response; @property(nonatomic) float priority; @property(nonatomic, copy) NSString *taskDescription;
@end
@interface NSObject (IPSessionDelegate)
- (void)URLSession:(NSURLSession *)s task:(NSURLSessionTask *)t didCompleteWithError:(NSError *)e;
@end
@interface AVURLAsset : NSObject
@property(nonatomic, readonly) NSURL *URL;
@end
@interface AVPlayerItem : NSObject
- (NSInteger)status;
@end
@interface AVPlayer : NSObject
@property(nonatomic) float rate, volume; @property(nonatomic) NSInteger actionAtItemEnd; @property(nonatomic, getter=isMuted) BOOL muted; @property(nonatomic) BOOL allowsExternalPlayback, automaticallyWaitsToMinimizeStalling, preventsDisplaySleepDuringVideoPlayback; - (AVPlayerItem *)currentItem;
@end
@interface AVPlayerLayer : CALayer
@property(nonatomic, retain) AVPlayer *player; @property(nonatomic, copy) NSString *videoGravity;
@end
@interface AVPlayerViewController : UIViewController
@property(nonatomic, retain) AVPlayer *player; @property(nonatomic, copy) NSString *videoGravity; @property(nonatomic) BOOL showsPlaybackControls, allowsPictureInPicturePlayback;
@end
@interface AVAssetReader : NSObject
@end
@interface AVAssetReaderTrackOutput : NSObject
@end
@interface AVMutableAudioMix : NSObject
@end
@interface AVMutableAudioMixInputParameters : NSObject
@end
@interface NSInputStream : NSObject
@end
typedef struct { float minimum, maximum, preferred; } CAFrameRateRange;
@interface NSProcessInfo : NSObject
@end
@interface NSString (IPFont)
- (CGSize)sizeWithFont:(UIFont *)f;
@end
