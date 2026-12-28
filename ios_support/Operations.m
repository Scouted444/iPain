/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
// NSOperation and its queues, with dependencies, priorities and operations that
// finish later than their start method does.
#import "full.h"
typedef struct { char data[64]; } Lock; int pthread_mutex_init(Lock *, void *), pthread_mutex_lock(Lock *), pthread_mutex_unlock(Lock *), pthread_cond_init(Lock *, void *), pthread_cond_wait(Lock *, Lock *), pthread_cond_broadcast(Lock *), pthread_main_np(void); int pthread_key_create(unsigned long *, void (*)(void *)); void *pthread_getspecific(unsigned long); int pthread_setspecific(unsigned long, const void *);
@interface NSObject (IPChange)
- (void)willChangeValueForKey:(NSString *)k; - (void)didChangeValueForKey:(NSString *)k;
@end
@interface NSMethodSignature : NSObject
@end
@interface NSInvocation : NSObject
+ (NSInvocation *)invocationWithMethodSignature:(NSMethodSignature *)s; - (void)setTarget:(id)t; - (void)setSelector:(SEL)s; - (void)setArgument:(void *)p atIndex:(NSInteger)i; - (void)retainArguments; - (void)invoke; - (void)getReturnValue:(void *)p; - (NSMethodSignature *)methodSignature;
@end
@interface NSObject (IPSignature)
- (NSMethodSignature *)methodSignatureForSelector:(SEL)s; - (NSUInteger)numberOfArguments; - (NSUInteger)methodReturnLength; - (const char *)methodReturnType;
@end
// One lock for everything keeps this simple. It's never held while code of the app runs.
static Lock lock, changed; static unsigned long currentQueue; __attribute__((constructor)) static void setUp(void) { pthread_mutex_init(&lock, NULL); pthread_cond_init(&changed, NULL); pthread_key_create(&currentQueue, NULL); }

@class NSOperationQueue;
@interface NSOperation : NSObject
@property(copy) void (^completionBlock)(void); @property NSInteger queuePriority, qualityOfService; @property double threadPriority; @property(copy) NSString *name;
@property(readonly, getter=isExecuting) BOOL executing; @property(readonly, getter=isFinished) BOOL finished; @property(readonly, getter=isCancelled) BOOL cancelled; @property(readonly, getter=isReady) BOOL ready; @property(readonly, copy) NSArray *dependencies;
- (void)start; - (void)main; - (void)cancel; - (void)addDependency:(NSOperation *)o;
@end
@interface NSOperationQueue : NSObject
@property NSInteger maxConcurrentOperationCount, qualityOfService; @property(getter=isSuspended) BOOL suspended; @property(copy) NSString *name; @property id underlyingQueue;
- (void)_ip_next; - (void)_ip_finished:(NSOperation *)o; - (void)addOperation:(NSOperation *)o;
@end
@implementation NSOperation { int _state; BOOL _wasCancelled, _wasReported; NSMutableArray *_needs; NSMutableArray *_waiting; @public NSOperationQueue *_queue; }
- (instancetype)init { if ((self = [super init])) { _threadPriority = 0.5; _qualityOfService = -1; } return self; }
- (BOOL)isExecuting { return _state == 1; } - (BOOL)isFinished { return _state == 2; } - (BOOL)isCancelled { return _wasCancelled; } - (BOOL)isConcurrent { return NO; } - (BOOL)isAsynchronous { return [self isConcurrent]; }
- (BOOL)isReady { if (self.isCancelled) return YES; pthread_mutex_lock(&lock); NSArray *needs = [_needs copy]; pthread_mutex_unlock(&lock); for (NSOperation *o in needs) if (!o.isFinished) return NO; return YES; }
- (NSArray *)dependencies { pthread_mutex_lock(&lock); NSArray *a = _needs ? [_needs copy] : @[]; pthread_mutex_unlock(&lock); return a; }
- (void)addDependency:(NSOperation *)o { if (!o || o == self) return; pthread_mutex_lock(&lock); if (!_needs) _needs = [NSMutableArray array]; if (![_needs containsObject:o]) [_needs addObject:o]; if (!o->_waiting) o->_waiting = [NSMutableArray array]; [o->_waiting addObject:self]; pthread_mutex_unlock(&lock); }
- (void)removeDependency:(NSOperation *)o { pthread_mutex_lock(&lock); [_needs removeObject:o]; [o->_waiting removeObject:self]; NSOperationQueue *q = _queue; pthread_mutex_unlock(&lock); [q _ip_next]; }
- (void)_ip_state:(int)s { NSString *const executing = @"isExecuting", *const finished = @"isFinished"; [self willChangeValueForKey:executing]; if (s == 2) [self willChangeValueForKey:finished]; _state = s; [self didChangeValueForKey:executing]; if (s == 2) [self didChangeValueForKey:finished]; }
- (void)start { if (self.isFinished) return; if (self.isCancelled) { [self _ip_state:2]; return; } [self _ip_state:1]; [self main]; [self _ip_state:2]; }
- (void)main {} - (void)cancel { [self willChangeValueForKey:@"isCancelled"]; _wasCancelled = YES; [self didChangeValueForKey:@"isCancelled"]; [_queue _ip_next]; }
/// Operations of an app say in this way that they have finished.
- (void)didChangeValueForKey:(NSString *)k {
	[super didChangeValueForKey:k]; if ([k isEqual:@"isReady"] || [k isEqual:@"ready"]) [_queue _ip_next]; if (![k isEqual:@"isFinished"] && ![k isEqual:@"finished"]) return; if (!self.isFinished) return;
	pthread_mutex_lock(&lock); BOOL again = _wasReported; _wasReported = YES; NSArray *waiting = [_waiting copy]; _waiting = nil; NSOperationQueue *q = _queue; pthread_mutex_unlock(&lock); if (again) return;
	void (^b)(void) = self.completionBlock; if (b) { self.completionBlock = nil; b(); }
	[q _ip_finished:self]; pthread_mutex_lock(&lock); pthread_cond_broadcast(&changed); pthread_mutex_unlock(&lock); for (NSOperation *o in waiting) [o->_queue _ip_next];
}
- (void)waitUntilFinished { while (!self.isFinished) { pthread_mutex_lock(&lock); if (!_wasReported) pthread_cond_wait(&changed, &lock); pthread_mutex_unlock(&lock); if (_wasReported) return; } }
@end
@interface NSBlockOperation : NSOperation
@end
@implementation NSBlockOperation { NSMutableArray *_blocks; }
+ (instancetype)blockOperationWithBlock:(void (^)(void))b { NSBlockOperation *o = [self new]; [o addExecutionBlock:b]; return o; } - (void)addExecutionBlock:(void (^)(void))b { if (!b) return; if (!_blocks) _blocks = [NSMutableArray array]; [_blocks addObject:[b copy]]; } - (NSArray *)executionBlocks { return _blocks ? [_blocks copy] : @[]; } - (void)main { for (void (^b)(void) in [_blocks copy]) b(); }
@end
@interface NSInvocationOperation : NSOperation
@property(readonly) NSInvocation *invocation;
@end
@implementation NSInvocationOperation
- (instancetype)initWithInvocation:(NSInvocation *)i { if ((self = [super init])) { _invocation = i; [i retainArguments]; } return self; }
- (instancetype)initWithTarget:(id)t selector:(SEL)s object:(id)o { NSMethodSignature *m = [t methodSignatureForSelector:s]; if (!m) return nil; NSInvocation *i = [NSInvocation invocationWithMethodSignature:m]; [i setTarget:t]; [i setSelector:s]; if ([(id)m numberOfArguments] > 2) [i setArgument:&o atIndex:2]; return [self initWithInvocation:i]; }
- (void)main { [_invocation invoke]; } - (id)result { if (!self.isFinished || *[(id)_invocation.methodSignature methodReturnType] != '@') return nil; __unsafe_unretained id r = nil; [_invocation getReturnValue:&r]; return r; }
@end

@implementation NSOperationQueue { NSMutableArray *_pending, *_running; id _target; BOOL _isMain; }
static NSOperationQueue *mainQueue; + (NSOperationQueue *)mainQueue { static dispatch_once_t once; dispatch_once(&once, ^{ mainQueue = [NSOperationQueue new]; mainQueue->_isMain = YES; mainQueue->_target = MAINQ; mainQueue.maxConcurrentOperationCount = 1; mainQueue.name = @"NSOperationQueue Main Queue"; }); return mainQueue; }
+ (NSOperationQueue *)currentQueue { NSOperationQueue *q = (__bridge id)pthread_getspecific(currentQueue); return q ?: pthread_main_np() ? [self mainQueue] : nil; }
- (instancetype)init { if ((self = [super init])) { _pending = [NSMutableArray array]; _running = [NSMutableArray array]; _maxConcurrentOperationCount = -1; _qualityOfService = -1; _target = dispatch_get_global_queue(0, 0); } return self; }
- (id)underlyingQueue { return _isMain ? _target : _underlyingQueue; } - (NSArray *)operations { pthread_mutex_lock(&lock); NSArray *a = [_running arrayByAddingObjectsFromArray:_pending]; pthread_mutex_unlock(&lock); return a; } - (NSUInteger)operationCount { return self.operations.count; } - (id)progress { return nil; }
- (void)addOperation:(NSOperation *)o { if (!o) return; pthread_mutex_lock(&lock); o->_queue = self; [_pending addObject:o]; pthread_mutex_unlock(&lock); [self _ip_next]; } - (void)addOperationWithBlock:(void (^)(void))b { [self addOperation:[NSBlockOperation blockOperationWithBlock:b]]; }
- (void)addOperations:(NSArray *)a waitUntilFinished:(BOOL)w { for (NSOperation *o in a) [self addOperation:o]; if (w) for (NSOperation *o in a) [o waitUntilFinished]; }
- (void)addBarrierBlock:(void (^)(void))b { NSBlockOperation *o = [NSBlockOperation blockOperationWithBlock:b]; for (NSOperation *other in self.operations) [o addDependency:other]; [self addOperation:o]; }
@synthesize suspended = _suspended; - (void)setSuspended:(BOOL)s { _suspended = s; if (!s) [self _ip_next]; } @synthesize maxConcurrentOperationCount = _maxConcurrentOperationCount; - (void)setMaxConcurrentOperationCount:(NSInteger)n { _maxConcurrentOperationCount = n; [self _ip_next]; }
/// Start as many operations as possible.
- (void)_ip_next {
	for (;;) {
		pthread_mutex_lock(&lock); NSArray *pending = [_pending copy]; BOOL isFull = _suspended || _running.count >= (_maxConcurrentOperationCount < 0 ? 6 : _maxConcurrentOperationCount); pthread_mutex_unlock(&lock); if (isFull || !pending.count) return;
		NSOperation *best = nil; for (NSOperation *o in pending) if ((!best || o.queuePriority > best.queuePriority) && o.isReady) best = o; if (!best) return;
		pthread_mutex_lock(&lock); BOOL isStill = [_pending containsObject:best]; if (isStill) { [_pending removeObject:best]; [_running addObject:best]; } pthread_mutex_unlock(&lock); if (!isStill) continue;
		dispatch_async(_underlyingQueue ?: _target, ^{ const void *old = pthread_getspecific(currentQueue); pthread_setspecific(currentQueue, (__bridge void *)self); if (best.isFinished) [self _ip_finished:best]; else [best start]; pthread_setspecific(currentQueue, old); });
	}
}
- (void)_ip_finished:(NSOperation *)o { pthread_mutex_lock(&lock); [_running removeObject:o]; [_pending removeObject:o]; o->_queue = nil; pthread_cond_broadcast(&changed); pthread_mutex_unlock(&lock); [self _ip_next]; }
- (void)cancelAllOperations { for (NSOperation *o in self.operations) [o cancel]; }
- (void)waitUntilAllOperationsAreFinished { pthread_mutex_lock(&lock); while (_running.count + _pending.count) pthread_cond_wait(&changed, &lock); pthread_mutex_unlock(&lock); }
@end
