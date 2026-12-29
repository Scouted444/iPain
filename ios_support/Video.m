/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
// Playing videos with AVFoundation. There's no decoder for the pictures and the
// sound yet, so they are black and silent. But everything else is true: size,
// length, and when a video has ended, which is what many games wait for before
// they go on after an intro.
#import "internal.h"
#import "ipain_metal.h"
#import "devices.h"
#pragma pack(push, 4)
typedef struct { long long value; int timescale; unsigned flags; long long epoch; } CMTime; typedef struct { CMTime start, duration; } CMTimeRange;
#pragma pack(pop)
extern const CMTime kCMTimeZero, kCMTimeInvalid, kCMTimeIndefinite; CMTime CMTimeMake(long long, int); CMTime CMTimeMakeWithSeconds(double, int); double CMTimeGetSeconds(CMTime);
extern NSString *const AVPlayerItemDidPlayToEndTimeNotification;
extern void *CVBufferRetain(void *); int CVPixelBufferCreate(void *a, size_t w, size_t h, unsigned f, void *attributes, void **out); void *CVPixelBufferGetBaseAddressOfPlane(void *, size_t); void *CVPixelBufferGetBaseAddress(void *); size_t CVPixelBufferGetBytesPerRow(void *), CVPixelBufferGetBytesPerRowOfPlane(void *, size_t), CVPixelBufferGetPlaneCount(void *), CVPixelBufferGetHeight(void *), CVPixelBufferGetHeightOfPlane(void *, size_t);
#define LATER(...) dispatch_async(MAINQ, __VA_ARGS__)
#define CHANGE(object, key, ...) [object willChangeValueForKey:key]; __VA_ARGS__; [object didChangeValueForKey:key]
extern NSString *const NSLocalizedDescriptionKey, *const kCVPixelBufferPixelFormatTypeKey;
@interface NSMutableData : NSData
+ (instancetype)data; - (void)appendData:(NSData *)d;
@end
@interface NSURL (IPVideo)
- (NSString *)scheme;
@end
@interface NSObject (IPVideoObserving)
- (void)willChangeValueForKey:(NSString *)k; - (void)didChangeValueForKey:(NSString *)k;
@end
static NSError *cannotOpen(void) { return [NSError errorWithDomain:@"AVFoundationErrorDomain" code:-11828 userInfo:@{NSLocalizedDescriptionKey: @"Cannot Open"}]; }

// === MP4 files ===
@interface _IPFormat : NSObject { @public unsigned type, kind; CGSize size; }
@end
@implementation _IPFormat
@end
unsigned CMFormatDescriptionGetMediaSubType(void *d) { return d ? ((__bridge _IPFormat *)d)->kind : 0; } unsigned CMFormatDescriptionGetMediaType(void *d) { return d ? ((__bridge _IPFormat *)d)->type : 0; }
CGSize CMVideoFormatDescriptionGetPresentationDimensions(void *d, BOOL a, BOOL b) { return d ? ((__bridge _IPFormat *)d)->size : CGSizeMake(0, 0); }
typedef struct { int width, height; } CMVideoDimensions; CMVideoDimensions CMVideoFormatDescriptionGetDimensions(void *d) { CGSize s = CMVideoFormatDescriptionGetPresentationDimensions(d, 0, 0); return (CMVideoDimensions){(int)s.width, (int)s.height}; }

@interface AVAssetTrack : NSObject { @public NSString *_mediaType; _IPFormat *_format; double _seconds; float _rate; int _number, _scale; __weak AVURLAsset *_asset; }
@end
@implementation AVAssetTrack
- (NSString *)mediaType { return _mediaType; } - (NSArray *)formatDescriptions { return _format ? @[_format] : @[]; } - (CGSize)naturalSize { return _format->size; } - (float)nominalFrameRate { return _rate; } - (CMTime)minFrameDuration { return CMTimeMake(1000, (int)(_rate * 1000)); }
- (int)trackID { return _number; } - (int)naturalTimeScale { return _scale; } - (CGAffineTransform)preferredTransform { return (CGAffineTransform){1, 0, 0, 1, 0, 0}; } - (CMTimeRange)timeRange { return (CMTimeRange){kCMTimeZero, CMTimeMakeWithSeconds(_seconds, _scale)}; }
- (BOOL)isEnabled { return YES; } - (BOOL)isPlayable { return YES; } - (BOOL)isDecodable { return YES; } - (NSString *)languageCode { return @"und"; } - (NSString *)extendedLanguageTag { return @"und"; } - (id)asset { return _asset; } - (float)preferredVolume { return 1; } - (float)estimatedDataRate { return 0; } - (BOOL)hasMediaCharacteristic:(NSString *)c { return NO; } - (NSArray *)segments { return @[]; }
@end

typedef const unsigned char *Bytes; struct box { Bytes p; unsigned long long n; };
static unsigned be32(Bytes p) { return (unsigned)p[0] << 24 | p[1] << 16 | p[2] << 8 | p[3]; } static unsigned long long be64(Bytes p) { return (unsigned long long)be32(p) << 32 | be32(p + 4); }
/// Find the nth box of a type. The result is its content.
static struct box find(struct box in, unsigned type, int nth) {
	while (in.n >= 8) {
		unsigned long long size = be32(in.p); unsigned header = 8; if (size == 1) { if (in.n < 16) break; size = be64(in.p + 8); header = 16; } if (!size) size = in.n; if (size < header || size > in.n) break;
		if (be32(in.p + 4) == type && !nth--) return (struct box){in.p + header, size - header};
		in.p += size; in.n -= size;
	}
	return (struct box){0, 0};
}
/// The time scale and length that a mvhd or mdhd box has
static double length(struct box b, int *scale) { int wide = b.n && b.p[0] == 1; if (b.n < (wide ? 32 : 20)) return 0; *scale = be32(b.p + (wide ? 20 : 12)); double units = wide ? be64(b.p + 24) : be32(b.p + 16); return *scale > 0 ? units / *scale : 0; }

// === Getting the content from the app ===
@interface AVAssetResourceLoadingContentInformationRequest : NSObject
@property(nonatomic, copy) NSString *contentType; @property(nonatomic) long long contentLength; @property(nonatomic) BOOL byteRangeAccessSupported; @property(nonatomic, copy) id renewalDate;
@end
@implementation AVAssetResourceLoadingContentInformationRequest
@end
@interface AVAssetResourceLoadingDataRequest : NSObject { @public NSMutableData *_data; }
@property(nonatomic) long long requestedOffset, currentOffset; @property(nonatomic) NSInteger requestedLength; @property(nonatomic) BOOL requestsAllDataToEndOfResource;
@end
@implementation AVAssetResourceLoadingDataRequest
- (void)respondWithData:(NSData *)d { if (!d) return; [_data appendData:d]; _currentOffset += d.length; }
@end
@interface AVAssetResourceLoadingRequest : NSObject { @public void (^_done)(NSError *); }
@property(nonatomic, retain) NSURLRequest *request; @property(nonatomic, retain) AVAssetResourceLoadingContentInformationRequest *contentInformationRequest; @property(nonatomic, retain) AVAssetResourceLoadingDataRequest *dataRequest; @property(nonatomic, getter=isFinished) BOOL finished; @property(nonatomic, retain) id response, redirect;
@end
@implementation AVAssetResourceLoadingRequest
- (BOOL)isCancelled { return NO; } - (void)_ip_finish:(NSError *)e { if (_finished) return; _finished = YES; void (^b)(NSError *) = _done; _done = nil; if (b) b(e); }
- (void)finishLoading { [self _ip_finish:nil]; } - (void)finishLoadingWithError:(NSError *)e { [self _ip_finish:e ?: cannotOpen()]; } - (void)finishLoadingWithResponse:(id)r data:(NSData *)d redirect:(id)x { [_dataRequest respondWithData:d]; [self _ip_finish:nil]; }
@end
@interface AVAssetResourceLoader : NSObject
@property(nonatomic, weak) id delegate; @property(nonatomic, retain) id delegateQueue; @property(nonatomic) BOOL preloadsEligibleContentKeys;
- (void)setDelegate:(id)d queue:(id)q;
@end
@interface NSObject (IPResourceLoaderDelegate)
- (BOOL)resourceLoader:(AVAssetResourceLoader *)l shouldWaitForLoadingOfRequestedResource:(AVAssetResourceLoadingRequest *)r;
@end
@implementation AVAssetResourceLoader
- (void)setDelegate:(id)d queue:(id)q { self.delegate = d; self.delegateQueue = q; }
@end

@implementation AVURLAsset { AVAssetResourceLoader *_loader; NSArray *_tracks; double _seconds; int _scale; int _state; NSMutableArray *_waiting; }
- (instancetype)initWithURL:(NSURL *)u options:(NSDictionary *)o { if ((self = [super init])) { _URL = u; _loader = [AVAssetResourceLoader new]; _tracks = @[]; } return self; }
+ (instancetype)URLAssetWithURL:(NSURL *)u options:(NSDictionary *)o { return [[self alloc] initWithURL:u options:o]; } + (instancetype)assetWithURL:(NSURL *)u { return [self URLAssetWithURL:u options:nil]; } + (BOOL)isPlayableExtendedMIMEType:(NSString *)t { return YES; }
- (BOOL)_ip_parse:(NSData *)data {
	struct box file = {data.bytes, data.length}, moov = find(file, 'moov', 0); if (!moov.n) return NO; _seconds = length(find(moov, 'mvhd', 0), &_scale);
	NSMutableArray *tracks = [NSMutableArray array]; struct box trak;
	for (int i = 0; (trak = find(moov, 'trak', i)).n; i++) {
		struct box mdia = find(trak, 'mdia', 0), hdlr = find(mdia, 'hdlr', 0), tkhd = find(trak, 'tkhd', 0), stbl = find(find(mdia, 'minf', 0), 'stbl', 0), stsd = find(stbl, 'stsd', 0), stsz = find(stbl, 'stsz', 0); if (hdlr.n < 12 || stsd.n < 16 || tkhd.n < 84) continue;
		// There's no sound yet. An app that finds it would wait for it.
		if (be32(hdlr.p + 8) != 'vide') continue;
		AVAssetTrack *t = [AVAssetTrack new]; t->_asset = self; t->_mediaType = @"vide"; t->_number = be32(tkhd.p + (tkhd.p[0] == 1 ? 20 : 12)); t->_seconds = length(find(mdia, 'mdhd', 0), &t->_scale); unsigned count = stsz.n >= 12 ? be32(stsz.p + 8) : 0; t->_rate = t->_seconds > 0 && count ? count / t->_seconds : 30;
		_IPFormat *f = t->_format = [_IPFormat new]; f->type = 'vide'; f->kind = be32(stsd.p + 12); f->size = CGSizeMake(be32(tkhd.p + tkhd.n - 8) >> 16, be32(tkhd.p + tkhd.n - 4) >> 16);
		if (f->size.width > 0 && f->size.height > 0) [tracks addObject:t];
	}
	_tracks = tracks; if (_seconds <= 0) for (AVAssetTrack *t in tracks) _seconds = MAX(_seconds, t->_seconds); if (_scale <= 0) _scale = 600; return tracks.count > 0 && _seconds > 0;
}
- (void)_ip_loaded:(NSData *)data { _state = data && [self _ip_parse:data] ? 2 : 3; NSArray *a = _waiting; _waiting = nil; for (void (^b)(void) in a) LATER(b); }
- (void)_ip_ask:(long long)offset length:(long long)n info:(BOOL)info done:(void (^)(AVAssetResourceLoadingRequest *, NSError *))done {
	id delegate = _loader.delegate; if (![delegate respondsToSelector:@selector(resourceLoader:shouldWaitForLoadingOfRequestedResource:)]) { done(nil, cannotOpen()); return; }
	AVAssetResourceLoadingRequest *r = [AVAssetResourceLoadingRequest new]; r.request = [NSURLRequest requestWithURL:_URL]; if (info) r.contentInformationRequest = [AVAssetResourceLoadingContentInformationRequest new];
	AVAssetResourceLoadingDataRequest *d = [AVAssetResourceLoadingDataRequest new]; d->_data = [NSMutableData data]; d.requestedOffset = d.currentOffset = offset; d.requestedLength = n; r.dataRequest = d;
	// The app has to be able to keep the request, but not the other way around.
	__block AVAssetResourceLoadingRequest *kept = r; r->_done = ^(NSError *e) { AVAssetResourceLoadingRequest *x = kept; kept = nil; done(x, e); };
	if (![delegate resourceLoader:_loader shouldWaitForLoadingOfRequestedResource:r]) [r finishLoadingWithError:nil];
}
- (void)_ip_load {
	if (_state) return; _state = 1; NSString *scheme = _URL.isFileURL ? @"file" : [_URL scheme];
	if ([scheme isEqualToString:@"file"]) { NSString *p = _URL.path; LATER(^{ [self _ip_loaded:[NSData dataWithContentsOfFile:p]]; }); return; }
	dispatch_async(_loader.delegateQueue ?: MAINQ, ^{
		[self _ip_ask:0 length:2 info:YES done:^(AVAssetResourceLoadingRequest *r, NSError *e) {
			long long size = r.contentInformationRequest.contentLength; if (e || size <= 0) { LATER(^{ [self _ip_loaded:nil]; }); return; }
			[self _ip_ask:0 length:size info:NO done:^(AVAssetResourceLoadingRequest *r2, NSError *e2) { NSData *d = e2 ? nil : r2.dataRequest->_data; LATER(^{ [self _ip_loaded:d]; }); }];
		}];
	});
}
- (void)loadValuesAsynchronouslyForKeys:(NSArray *)k completionHandler:(void (^)(void))b { if (_state >= 2) { if (b) LATER(b); return; } if (!_waiting) _waiting = [NSMutableArray array]; if (b) [_waiting addObject:[b copy]]; [self _ip_load]; }
- (NSInteger)statusOfValueForKey:(NSString *)k error:(NSError **)e { if (e) *e = _state == 3 ? cannotOpen() : nil; return _state; }
- (void)_ip_become:(AVURLAsset *)a seconds:(double)s { if (a) { _tracks = a->_tracks; _scale = a->_scale; } _seconds = s; _state = 2; }
- (AVAssetResourceLoader *)resourceLoader { return _loader; } - (NSArray *)tracks { return _tracks; } - (NSArray *)tracksWithMediaType:(NSString *)t { NSMutableArray *a = [NSMutableArray array]; for (AVAssetTrack *x in _tracks) if ([x.mediaType isEqualToString:t]) [a addObject:x]; return a; } - (NSArray *)tracksWithMediaCharacteristic:(NSString *)c { return @[]; } - (id)trackWithTrackID:(int)n { for (AVAssetTrack *x in _tracks) if (x.trackID == n) return x; return nil; }
- (CMTime)duration { return _state == 2 ? CMTimeMakeWithSeconds(_seconds, _scale) : kCMTimeIndefinite; } - (BOOL)isPlayable { return _state == 2; } - (BOOL)isReadable { return NO; } - (BOOL)isExportable { return NO; } - (BOOL)isComposable { return NO; } - (BOOL)hasProtectedContent { return NO; } - (float)preferredRate { return 1; } - (float)preferredVolume { return 1; } - (CGAffineTransform)preferredTransform { return (CGAffineTransform){1, 0, 0, 1, 0, 0}; } - (CGSize)naturalSize { return _tracks.count ? [(AVAssetTrack *)_tracks[0] naturalSize] : CGSizeMake(0, 0); } - (NSArray *)metadata { return @[]; } - (NSArray *)commonMetadata { return @[]; } - (void)cancelLoading {}
@end

/// Unity puts every video into one of these. One video is enough so far.
@interface AVMutableComposition : AVURLAsset
@end
@implementation AVMutableComposition { double _length; }
+ (instancetype)composition { return [self new]; } + (instancetype)compositionWithURLAssetInitializationOptions:(id)o { return [self new]; } - (instancetype)init { if ((self = [super initWithURL:nil options:nil])) [self _ip_become:nil seconds:0]; return self; }
static double seconds(CMTime t) { double s = CMTimeGetSeconds(t); return s == s ? s : 0; }
- (BOOL)insertTimeRange:(CMTimeRange)r ofAsset:(AVURLAsset *)a atTime:(CMTime)t error:(NSError **)e { if (![a isKindOfClass:[AVURLAsset class]] || !a.isPlayable) { if (e) *e = cannotOpen(); return NO; } _length += MIN(seconds(r.duration), seconds(a.duration)); [self _ip_become:a seconds:_length]; return YES; }
- (void)scaleTimeRange:(CMTimeRange)r toDuration:(CMTime)d { _length = MAX(_length - seconds(r.duration) + seconds(d), 0); [self _ip_become:nil seconds:_length]; } - (void)removeTimeRange:(CMTimeRange)r { _length = MAX(_length - seconds(r.duration), 0); [self _ip_become:nil seconds:_length]; }
- (id)copyWithZone:(void *)z { return self; } - (id)mutableCopyWithZone:(void *)z { return self; }
@end

// === Playing ===
@interface AVPlayerItemTrack : NSObject
@property(nonatomic, retain) AVAssetTrack *assetTrack; @property(nonatomic, getter=isEnabled) BOOL enabled;
@end
@implementation AVPlayerItemTrack
- (float)currentVideoFrameRate { return [_assetTrack nominalFrameRate]; }
@end
@interface AVPlayerItemVideoOutput : NSObject { @public __weak AVPlayerItem *_item; long long _shown; unsigned _format; }
@property(nonatomic, weak) id delegate; @property(nonatomic, retain) id delegateQueue; @property(nonatomic) BOOL suppressesPlayerRendering;
@end
@interface AVPlayer ()
- (double)_ip_now; - (void)_ip_moved;
@end
@interface AVPlayerItem () { @public AVURLAsset *_asset; NSInteger _status; NSArray *_tracks; NSMutableArray *_outputs; double _position; __weak AVPlayer *_player; }
@property(nonatomic, retain) id audioMix; @property(nonatomic, copy) NSString *audioTimePitchAlgorithm; @property(nonatomic) CMTime forwardPlaybackEndTime, reversePlaybackEndTime; @property(nonatomic) double preferredForwardBufferDuration, preferredPeakBitRate;
@end
@implementation AVPlayerItem
- (instancetype)initWithAsset:(AVURLAsset *)a { if ((self = [super init])) { _asset = a; _outputs = [NSMutableArray new]; _tracks = @[]; } return self; } - (instancetype)initWithAsset:(id)a automaticallyLoadedAssetKeys:(NSArray *)k { return [self initWithAsset:a]; } - (instancetype)initWithURL:(NSURL *)u { return [self initWithAsset:[AVURLAsset URLAssetWithURL:u options:nil]]; }
+ (instancetype)playerItemWithAsset:(id)a { return [[self alloc] initWithAsset:a]; } + (instancetype)playerItemWithAsset:(id)a automaticallyLoadedAssetKeys:(NSArray *)k { return [[self alloc] initWithAsset:a]; } + (instancetype)playerItemWithURL:(NSURL *)u { return [[self alloc] initWithURL:u]; }
/// Items get ready once there's a player for them.
- (void)_ip_prepare:(AVPlayer *)p {
	_player = p; if (_status) return;
	[_asset loadValuesAsynchronouslyForKeys:@[@"tracks"] completionHandler:^{
		if (self->_status) return; BOOL ok = [self->_asset isKindOfClass:[AVURLAsset class]] && self->_asset.isPlayable; NSMutableArray *a = [NSMutableArray array]; if (ok) for (AVAssetTrack *t in self->_asset.tracks) { AVPlayerItemTrack *x = [AVPlayerItemTrack new]; x.assetTrack = t; x.enabled = YES; [a addObject:x]; }
		CHANGE(self, @"tracks", self->_tracks = a); CHANGE(self, @"duration", ); CHANGE(self, @"presentationSize", ); CHANGE(self, @"status", self->_status = ok ? 1 : 2); [self->_player _ip_moved];
	}];
}
- (NSInteger)status { return _status; } - (NSError *)error { return _status == 2 ? cannotOpen() : nil; } - (id)asset { return _asset; } - (NSArray *)tracks { return _tracks; } - (CMTime)duration { return _status == 1 ? _asset.duration : kCMTimeIndefinite; } - (CGSize)presentationSize { return _status == 1 ? _asset.naturalSize : CGSizeMake(0, 0); }
- (double)_ip_seconds { AVPlayer *p = _player; return p ? [p _ip_now] : _position; } - (CMTime)currentTime { return CMTimeMakeWithSeconds([self _ip_seconds], 90000); }
- (void)seekToTime:(CMTime)t toleranceBefore:(CMTime)a toleranceAfter:(CMTime)b completionHandler:(void (^)(BOOL))done { double s = CMTimeGetSeconds(t), end = _status == 1 ? CMTimeGetSeconds(_asset.duration) : 0; _position = s == s ? MIN(MAX(s, 0), end) : 0; for (AVPlayerItemVideoOutput *o in _outputs) o->_shown = -1; [_player _ip_moved]; if (done) LATER(^{ done(YES); }); }
- (void)seekToTime:(CMTime)t { [self seekToTime:t toleranceBefore:kCMTimeZero toleranceAfter:kCMTimeZero completionHandler:nil]; } - (void)seekToTime:(CMTime)t toleranceBefore:(CMTime)a toleranceAfter:(CMTime)b { [self seekToTime:t toleranceBefore:a toleranceAfter:b completionHandler:nil]; } - (void)seekToTime:(CMTime)t completionHandler:(void (^)(BOOL))d { [self seekToTime:t toleranceBefore:kCMTimeZero toleranceAfter:kCMTimeZero completionHandler:d]; } - (void)cancelPendingSeeks {}
- (float)_ip_rate { return _asset.tracks.count ? [(AVAssetTrack *)_asset.tracks[0] nominalFrameRate] : 30; } - (void)stepByCount:(NSInteger)n { [self seekToTime:CMTimeMakeWithSeconds([self _ip_seconds] + n / [self _ip_rate], 90000)]; } - (BOOL)canStepForward { return YES; } - (BOOL)canStepBackward { return YES; } - (BOOL)canPlayFastForward { return YES; } - (BOOL)canPlaySlowForward { return YES; } - (BOOL)canPlayReverse { return NO; }
- (void)addOutput:(AVPlayerItemVideoOutput *)o { if (!o) return; [_outputs addObject:o]; if ([o isKindOfClass:[AVPlayerItemVideoOutput class]]) { o->_item = self; o->_shown = -1; } } - (void)removeOutput:(id)o { [_outputs removeObject:o]; } - (NSArray *)outputs { return [_outputs copy]; }
- (NSArray *)loadedTimeRanges { return @[]; } - (NSArray *)seekableTimeRanges { return @[]; } - (BOOL)isPlaybackLikelyToKeepUp { return _status == 1; } - (BOOL)isPlaybackBufferFull { return _status == 1; } - (BOOL)isPlaybackBufferEmpty { return _status != 1; }
@end

@implementation AVPlayer { AVPlayerItem *_item; float _rate; double _since; unsigned _turn; }
@synthesize actionAtItemEnd = _actionAtItemEnd, volume = _volume, muted = _muted, allowsExternalPlayback = _allowsExternalPlayback, automaticallyWaitsToMinimizeStalling = _automaticallyWaitsToMinimizeStalling, preventsDisplaySleepDuringVideoPlayback = _preventsDisplaySleepDuringVideoPlayback;
- (instancetype)init { if ((self = [super init])) { _volume = 1; _actionAtItemEnd = 1; _automaticallyWaitsToMinimizeStalling = YES; } return self; } - (instancetype)initWithPlayerItem:(AVPlayerItem *)i { if ((self = [self init])) [self replaceCurrentItemWithPlayerItem:i]; return self; } - (instancetype)initWithURL:(NSURL *)u { return [self initWithPlayerItem:[AVPlayerItem playerItemWithURL:u]]; } + (instancetype)playerWithPlayerItem:(id)i { return [[self alloc] initWithPlayerItem:i]; } + (instancetype)playerWithURL:(NSURL *)u { return [[self alloc] initWithURL:u]; }
- (void)replaceCurrentItemWithPlayerItem:(AVPlayerItem *)i { if (i == _item) return; if (_item) { _item->_position = [self _ip_now]; _item->_player = nil; } CHANGE(self, @"currentItem", _item = i); _turn++; [i _ip_prepare:self]; [self _ip_moved]; } - (AVPlayerItem *)currentItem { return _item; } - (NSInteger)status { return 1; } - (NSError *)error { return nil; }
- (double)_ip_end { return _item && _item->_status == 1 ? CMTimeGetSeconds(_item->_asset.duration) : 0; }
/// The position is what it was at `_since`, plus the time that went by.
- (double)_ip_now { if (!_item) return 0; if (!_rate || _item->_status != 1) return _item->_position; double t = _item->_position + (CACurrentMediaTime() - _since) * _rate; return MIN(MAX(t, 0), [self _ip_end]); }
/// After anything changed: find out when the end will be.
- (void)_ip_moved {
	_since = CACurrentMediaTime(); unsigned turn = ++_turn; if (!_item || _item->_status != 1 || _rate <= 0) return;
	double left = MAX(([self _ip_end] - _item->_position) / _rate, 0); __weak AVPlayer *weak = self;
	dispatch_after(dispatch_time(0, (long long)(left * 1e9)), MAINQ, ^{ AVPlayer *p = weak; if (p && p->_turn == turn) [p _ip_ended]; });
}
- (void)_ip_ended { AVPlayerItem *i = _item; i->_position = [self _ip_end]; _since = CACurrentMediaTime(); _turn++; if (_actionAtItemEnd != 2) { CHANGE(self, @"rate", _rate = 0); } [[NSNotificationCenter defaultCenter] postNotificationName:AVPlayerItemDidPlayToEndTimeNotification object:i]; }
- (float)rate { return _rate; } - (void)setRate:(float)r { if (_item) _item->_position = [self _ip_now]; [self willChangeValueForKey:@"timeControlStatus"]; _rate = r; [self didChangeValueForKey:@"timeControlStatus"]; [self _ip_moved]; } - (void)play { self.rate = 1; } - (void)pause { self.rate = 0; } - (void)playImmediatelyAtRate:(float)r { self.rate = r; } - (NSInteger)timeControlStatus { return _rate ? 2 : 0; } - (id)reasonForWaitingToPlay { return nil; } - (float)defaultRate { return 1; }
- (CMTime)currentTime { return CMTimeMakeWithSeconds([self _ip_now], 90000); } - (void)seekToTime:(CMTime)t { [_item seekToTime:t]; } - (void)seekToTime:(CMTime)t completionHandler:(void (^)(BOOL))d { [_item seekToTime:t completionHandler:d]; } - (void)seekToTime:(CMTime)t toleranceBefore:(CMTime)a toleranceAfter:(CMTime)b { [_item seekToTime:t]; } - (void)seekToTime:(CMTime)t toleranceBefore:(CMTime)a toleranceAfter:(CMTime)b completionHandler:(void (^)(BOOL))d { [_item seekToTime:t completionHandler:d]; }
- (id)addPeriodicTimeObserverForInterval:(CMTime)t queue:(id)q usingBlock:(void (^)(CMTime))b { return [NSObject new]; } - (id)addBoundaryTimeObserverForTimes:(NSArray *)t queue:(id)q usingBlock:(void (^)(void))b { return [NSObject new]; } - (void)removeTimeObserver:(id)o {} - (BOOL)isExternalPlaybackActive { return NO; } - (void)prerollAtRate:(float)r completionHandler:(void (^)(BOOL))b { if (b) LATER(^{ b(YES); }); } - (void)cancelPendingPrerolls {}
@end
@implementation AVPlayerLayer
+ (instancetype)playerLayerWithPlayer:(AVPlayer *)p { AVPlayerLayer *l = [self new]; l.player = p; return l; } - (BOOL)isReadyForDisplay { return self.player.currentItem.status == 1; } - (CGRect)videoRect { return self.bounds; }
@end
@implementation AVPlayerViewController
@end

// === Pictures ===
@implementation AVPlayerItemVideoOutput
- (instancetype)initWithPixelBufferAttributes:(NSDictionary *)a { if ((self = [super init])) { id f = a[kCVPixelBufferPixelFormatTypeKey]; if ([f isKindOfClass:[NSArray class]]) f = [f firstObject]; _format = f ? (unsigned)[f integerValue] : 'BGRA'; _shown = -1; } return self; } - (instancetype)initWithOutputSettings:(NSDictionary *)a { return [self initWithPixelBufferAttributes:a]; } - (instancetype)init { return [self initWithPixelBufferAttributes:nil]; }
- (void)setDelegate:(id)d queue:(id)q { self.delegate = d; self.delegateQueue = q; } - (void)requestNotificationOfMediaDataChangeWithAdvanceInterval:(double)i { id d = self.delegate; if ([d respondsToSelector:@selector(outputMediaDataWillChange:)]) dispatch_async(self.delegateQueue ?: MAINQ, ^{ [d outputMediaDataWillChange:self]; }); } - (void)outputMediaDataWillChange:(id)o {}
- (CMTime)itemTimeForHostTime:(double)t { AVPlayerItem *i = _item; return i ? CMTimeMakeWithSeconds([i _ip_seconds], 90000) : kCMTimeInvalid; } - (CMTime)itemTimeForMachAbsoluteTime:(long long)t { return [self itemTimeForHostTime:0]; }
- (long long)_ip_frame:(CMTime)t { double s = CMTimeGetSeconds(t); AVPlayerItem *i = _item; return i && i->_status == 1 && s == s ? (long long)(MAX(s, 0) * [i _ip_rate] + 0.001) : -1; }
- (BOOL)hasNewPixelBufferForItemTime:(CMTime)t { long long f = [self _ip_frame:t]; return f >= 0 && f != _shown; }
- (void *)copyPixelBufferForItemTime:(CMTime)t itemTimeForDisplay:(CMTime *)shown {
	long long f = [self _ip_frame:t]; AVPlayerItem *i = _item; if (f < 0 || f == _shown) return NULL; _shown = f; if (shown) *shown = CMTimeMakeWithSeconds(f / [i _ip_rate], 90000);
	CGSize s = i.presentationSize; void *b = NULL; if (CVPixelBufferCreate(NULL, (size_t)s.width, (size_t)s.height, _format, NULL, &b)) return NULL;
	if (CVPixelBufferGetPlaneCount(b) == 2) { memset(CVPixelBufferGetBaseAddressOfPlane(b, 0), _format == '420v' ? 16 : 0, CVPixelBufferGetBytesPerRowOfPlane(b, 0) * CVPixelBufferGetHeightOfPlane(b, 0)); memset(CVPixelBufferGetBaseAddressOfPlane(b, 1), 128, CVPixelBufferGetBytesPerRowOfPlane(b, 1) * CVPixelBufferGetHeightOfPlane(b, 1)); }
	else if (_format == 'BGRA') { unsigned *p = CVPixelBufferGetBaseAddress(b); for (size_t n = CVPixelBufferGetBytesPerRow(b) / 4 * CVPixelBufferGetHeight(b); n--;) *p++ = 0xff000000; }
	return b;
}
@end
@interface _IPTextureCache : NSObject { @public id<MTLDevice> device; }
@end
@implementation _IPTextureCache
@end
@interface _IPMetalTexture : NSObject { @public id<MTLTexture> texture; }
@end
@implementation _IPMetalTexture
@end
int CVMetalTextureCacheCreate(void *a, void *attributes, id<MTLDevice> device, void *t, void **out) { _IPTextureCache *c = [_IPTextureCache new]; c->device = device; *out = (__bridge_retained void *)c; return 0; } void CVMetalTextureCacheFlush(void *c, unsigned long long f) {}
int CVMetalTextureCacheCreateTextureFromImage(void *a, void *cache, void *image, void *attributes, NSUInteger format, size_t w, size_t h, size_t plane, void **out) {
	*out = NULL; if (!cache || !image) return -6661; BOOL planar = CVPixelBufferGetPlaneCount(image) > 0; void *data = planar ? CVPixelBufferGetBaseAddressOfPlane(image, plane) : CVPixelBufferGetBaseAddress(image); size_t row = planar ? CVPixelBufferGetBytesPerRowOfPlane(image, plane) : CVPixelBufferGetBytesPerRow(image); if (!data) return -6661;
	id<MTLTexture> t = [((__bridge _IPTextureCache *)cache)->device newTextureWithDescriptor:[MTLTextureDescriptor texture2DDescriptorWithPixelFormat:format width:w height:h mipmapped:NO]]; if (!t) return -6684;
	[t replaceRegion:MTLRegionMake2D(0, 0, w, h) mipmapLevel:0 withBytes:data bytesPerRow:row]; _IPMetalTexture *m = [_IPMetalTexture new]; m->texture = t; *out = (__bridge_retained void *)m; return 0;
}
id<MTLTexture> CVMetalTextureGetTexture(void *t) { return t ? ((__bridge _IPMetalTexture *)t)->texture : nil; } BOOL CVMetalTextureIsFlipped(void *t) { return NO; }
