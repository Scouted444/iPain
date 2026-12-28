/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! Grand Central Dispatch (libdispatch, iOS 4+).
//!
//! Part of iPain, not of upstream touchHLE.
//!
//! The main queue is drained by the main run loop. Work for other queues runs
//! on guest threads that are spawned on demand and exit once the queue is
//! empty. Dispatch objects are Objective-C objects, because since iOS 6 the
//! compiler treats them as such when ARC is in use.

use crate::abi::{CallFromHost, GuestFunction};
use crate::dyld::{
    export_c_func, ConstantExports, FunctionExports, HostConstant, HostFunction,
};
use crate::environment::ThreadId;
use crate::libc::pthread::thread::{pthread_create, pthread_t};
use crate::libc::semaphore::{host_create_semaphore, host_destroy_semaphore, sem_post, sem_t, sem_wait};
use crate::mem::{ConstPtr, ConstVoidPtr, GuestUSize, MutPtr, MutVoidPtr, Ptr};
use crate::objc::blocks::{call_block, invoke_fn, _Block_copy, _Block_release};
use crate::objc::{
    id, msg, msg_send, msg_class, nil, objc_classes, release, retain, ClassExports, HostObject,
};
use crate::Environment;
use std::collections::{HashMap, HashSet, VecDeque};
use std::time::{Duration, Instant};

type DispatchTime = u64;
const DISPATCH_TIME_NOW: DispatchTime = 0;
const DISPATCH_TIME_FOREVER: DispatchTime = !0;

/// Maximum number of threads working on a single concurrent queue. This is
/// generous because blocked threads count too.
const MAX_WORKERS: usize = 32;

#[derive(Default)]
pub struct State {
    main_queue: Option<id>,
    global_queues: HashMap<i32, id>,
    concurrent_attr: Option<MutVoidPtr>,
    worker_fn: Option<GuestFunction>,
    current_queues: HashMap<ThreadId, id>,
    delayed: Vec<(Instant, id, WorkItem)>,
    /// Active timer sources (strong references).
    sources: Vec<id>,
    once_in_progress: HashSet<MutPtr<i32>>,
}

#[derive(Copy, Clone)]
enum Work {
    /// Strong reference
    Block(id),
    Function(GuestFunction, MutVoidPtr),
    /// Send a message without arguments. The reference is strong.
    Message(id, &'static str),
}

struct WorkItem {
    work: Work,
    /// Group to leave once done.
    group: Option<id>,
    /// Semaphore to signal once done, for synchronous dispatch.
    semaphore: Option<MutPtr<sem_t>>,
}

#[derive(Copy, Clone, PartialEq, Eq)]
enum QueueKind {
    Main,
    Concurrent,
    Serial,
}

struct QueueHostObject {
    kind: QueueKind,
    label: ConstPtr<u8>,
    pending: VecDeque<WorkItem>,
    workers: usize,
    suspend_count: i32,
}
impl HostObject for QueueHostObject {}

struct GroupHostObject {
    count: i32,
    /// Queues are strong references.
    notify: Vec<(id, WorkItem)>,
}
impl HostObject for GroupHostObject {}

struct SemaphoreHostObject {
    sem: MutPtr<sem_t>,
}
impl HostObject for SemaphoreHostObject {}

struct SourceHostObject {
    queue: id,
    event_handler: id,
    cancel_handler: id,
    next: Option<Instant>,
    interval: Option<Duration>,
    suspend_count: i32,
    cancelled: bool,
    handle: GuestUSize,
    mask: GuestUSize,
    /// Whether values get added with `|` instead of `+`
    is_or: bool,
    data: u64,
}
impl HostObject for SourceHostObject {}

pub const CLASSES: ClassExports = objc_classes! {

(env, this, _cmd);

@implementation OS_dispatch_object: NSObject
@end

@implementation OS_dispatch_queue: OS_dispatch_object
@end

// The main queue and global queues live forever.
@implementation OS_dispatch_queue_static: OS_dispatch_queue
- (id)retain { this }
- (())release {}
- (id)autorelease { this }
@end

@implementation OS_dispatch_group: OS_dispatch_object
@end

@implementation OS_dispatch_semaphore: OS_dispatch_object
- (())dealloc {
    let sem = env.objc.borrow::<SemaphoreHostObject>(this).sem;
    host_destroy_semaphore(env, sem);
    env.objc.dealloc_object(this, &mut env.mem)
}
@end

@implementation OS_dispatch_source: OS_dispatch_object
- (())dealloc {
    let &SourceHostObject { queue, event_handler, cancel_handler, .. } = env.objc.borrow(this);
    _Block_release(env, event_handler);
    _Block_release(env, cancel_handler);
    release(env, queue);
    env.objc.dealloc_object(this, &mut env.mem)
}
@end

};

fn state(env: &mut Environment) -> &mut State {
    &mut env.libc_state.dispatch
}

fn new_static_queue(env: &mut Environment, kind: QueueKind, label: &str) -> id {
    let label = env.mem.alloc_and_write_cstr(label.as_bytes()).cast_const();
    let class = env
        .objc
        .get_known_class("OS_dispatch_queue_static", &mut env.mem);
    env.objc.alloc_static_object(
        class,
        Box::new(QueueHostObject {
            kind,
            label,
            pending: VecDeque::new(),
            workers: 0,
            suspend_count: 0,
        }),
        &mut env.mem,
    )
}

pub fn dispatch_get_main_queue(env: &mut Environment) -> id {
    if let Some(queue) = state(env).main_queue {
        return queue;
    }
    let queue = new_static_queue(env, QueueKind::Main, "com.apple.main-thread");
    state(env).main_queue = Some(queue);
    queue
}

pub fn dispatch_get_global_queue(env: &mut Environment, priority: i32, _flags: u32) -> id {
    if let Some(&queue) = state(env).global_queues.get(&priority) {
        return queue;
    }
    let queue = new_static_queue(env, QueueKind::Concurrent, "com.apple.root.default-qos");
    state(env).global_queues.insert(priority, queue);
    queue
}

pub fn dispatch_queue_create(env: &mut Environment, label: ConstPtr<u8>, attr: MutVoidPtr) -> id {
    let label = if label.is_null() {
        env.mem.alloc_and_write_cstr(b"").cast_const()
    } else {
        let label = env.mem.cstr_at(label).to_vec();
        env.mem.alloc_and_write_cstr(&label).cast_const()
    };
    let kind = if !attr.is_null() && state(env).concurrent_attr == Some(attr) {
        QueueKind::Concurrent
    } else {
        QueueKind::Serial
    };
    let class = env.objc.get_known_class("OS_dispatch_queue", &mut env.mem);
    env.objc.alloc_object(
        class,
        Box::new(QueueHostObject {
            kind,
            label,
            pending: VecDeque::new(),
            workers: 0,
            suspend_count: 0,
        }),
        &mut env.mem,
    )
}

fn dispatch_get_current_queue(env: &mut Environment) -> id {
    let thread = env.current_thread;
    if let Some(&queue) = state(env).current_queues.get(&thread) {
        queue
    } else if thread == 0 {
        dispatch_get_main_queue(env)
    } else {
        dispatch_get_global_queue(env, 0, 0)
    }
}

fn dispatch_queue_get_label(env: &mut Environment, queue: id) -> ConstPtr<u8> {
    let queue = if queue == nil {
        dispatch_get_current_queue(env)
    } else {
        queue
    };
    env.objc.borrow::<QueueHostObject>(queue).label
}

fn dispatch_set_target_queue(_env: &mut Environment, object: id, queue: id) {
    log_dbg!("dispatch_set_target_queue({object:?}, {queue:?}) (ignored)");
}

fn dispatch_retain(env: &mut Environment, object: id) {
    retain(env, object);
}
fn dispatch_release(env: &mut Environment, object: id) {
    release(env, object);
}

fn run_item_with_pool(env: &mut Environment, queue: id, item: WorkItem) {
    let pool: id = msg_class![env; NSAutoreleasePool new];
    run_item(env, queue, item);
    release(env, pool);
}
/// Run some work and tell everyone waiting for it that it's done.
fn run_item(env: &mut Environment, queue: id, item: WorkItem) {
    let WorkItem {
        work,
        group,
        semaphore,
    } = item;
    let thread = env.current_thread;
    let old_queue = state(env).current_queues.insert(thread, queue);

    match work {
        Work::Block(block) => {
            call_block(env, block);
            _Block_release(env, block);
        }
        Work::Function(function, context) => {
            () = function.call_from_host(env, (context,));
        }
        Work::Message(object, sel) => {
            let sel = env.objc.lookup_selector(sel).unwrap();
            () = msg_send(env, (object, sel));
            release(env, object);
        }
    }
    match old_queue {
        Some(old_queue) => state(env).current_queues.insert(thread, old_queue),
        None => state(env).current_queues.remove(&thread),
    };
    if let Some(group) = group {
        dispatch_group_leave(env, group);
        release(env, group);
    }
    if let Some(semaphore) = semaphore {
        sem_post(env, semaphore);
    }
}

/// Entry point of worker threads. Takes ownership of a reference to the queue.
fn _ipain_dispatch_worker(env: &mut Environment, queue: MutVoidPtr) -> MutVoidPtr {
    let queue: id = queue.cast();
    loop {
        let host_obj = env.objc.borrow_mut::<QueueHostObject>(queue);
        if host_obj.suspend_count > 0 {
            break;
        }
        let Some(item) = host_obj.pending.pop_front() else {
            break;
        };
        run_item_with_pool(env, queue, item);
    }
    env.objc.borrow_mut::<QueueHostObject>(queue).workers -= 1;
    release(env, queue);
    Ptr::null()
}

fn spawn_workers_if_needed(env: &mut Environment, queue: id) {
    let host_obj = env.objc.borrow_mut::<QueueHostObject>(queue);
    let max_workers = match host_obj.kind {
        QueueKind::Main => return,
        QueueKind::Serial => 1,
        QueueKind::Concurrent => MAX_WORKERS,
    };
    if host_obj.suspend_count > 0 || host_obj.pending.is_empty() || host_obj.workers >= max_workers
    {
        return;
    }
    host_obj.workers += 1;
    retain(env, queue);

    let worker_fn = if let Some(worker_fn) = state(env).worker_fn {
        worker_fn
    } else {
        let host_fn: HostFunction =
            &(_ipain_dispatch_worker as fn(&mut Environment, MutVoidPtr) -> MutVoidPtr);
        let worker_fn =
            env.dyld
                .create_guest_function(&mut env.mem, "__ipain_dispatch_worker", host_fn);
        state(env).worker_fn = Some(worker_fn);
        worker_fn
    };
    let thread_ptr: MutPtr<pthread_t> = env.mem.alloc(4).cast();
    pthread_create(env, thread_ptr, Ptr::null(), worker_fn, queue.cast());
    env.mem.free(thread_ptr.cast());
}

fn enqueue(env: &mut Environment, queue: id, item: WorkItem) {
    assert!(queue != nil, "Attempt to dispatch to a nil queue");
    env.objc
        .borrow_mut::<QueueHostObject>(queue)
        .pending
        .push_back(item);
    spawn_workers_if_needed(env, queue);
}

/// Start what `dispatch_after()` and timers want to have done by now, on
/// threads of the queues it's for. If `with_main` is false, work for the main
/// queue is left alone. Returns whether there was something to start.
fn start_due_work(env: &mut Environment, with_main: bool) -> bool {
    let now = Instant::now();
    let mut started = false;
    let is_wanted = |env: &Environment, queue: id| {
        with_main
            || !matches!(
                env.objc.borrow::<QueueHostObject>(queue).kind,
                QueueKind::Main
            )
    };

    // dispatch_after()
    let mut i = 0;
    let mut due = Vec::new();
    while i < state(env).delayed.len() {
        let (when, queue, _) = state(env).delayed[i];
        if when <= now && is_wanted(env, queue) {
            due.push(state(env).delayed.remove(i));
        } else {
            i += 1;
        }
    }
    due.sort_by_key(|&(when, ..)| when);
    for (_, queue, item) in due {
        enqueue(env, queue, item);
        release(env, queue);
        started = true;
    }

    // Timer sources
    for source in state(env).sources.clone() {
        let host_obj = env.objc.borrow::<SourceHostObject>(source);
        let queue = host_obj.queue;
        if host_obj.suspend_count > 0
            || host_obj.next.is_none_or(|next| next > now)
            || !is_wanted(env, queue)
        {
            continue;
        }
        let host_obj = env.objc.borrow_mut::<SourceHostObject>(source);
        // Like the real thing, coalesce missed ticks.
        host_obj.next = host_obj.interval.map(|interval| {
            let next = host_obj.next.unwrap() + interval;
            next.max(now)
        });
        let handler = host_obj.event_handler;
        if handler != nil {
            let block = _Block_copy(env, handler);
            dispatch_work(env, queue, Work::Block(block), None);
            started = true;
        }
    }
    started
}

/// Time of the next thing [start_due_work] has to do, if any.
fn next_due_work(env: &mut Environment, with_main: bool) -> Option<Instant> {
    let mut times: Vec<(Instant, id)> = state(env)
        .delayed
        .iter()
        .map(|&(when, queue, _)| (when, queue))
        .collect();
    for source in state(env).sources.clone() {
        let host_obj = env.objc.borrow::<SourceHostObject>(source);
        if let (true, Some(next)) = (host_obj.suspend_count <= 0, host_obj.next) {
            times.push((next, host_obj.queue));
        }
    }
    times
        .into_iter()
        .filter(|&(_, queue)| {
            with_main
                || !matches!(
                    env.objc.borrow::<QueueHostObject>(queue).kind,
                    QueueKind::Main
                )
        })
        .map(|(when, _)| when)
        .min()
}

/// For use by the scheduler, when every thread is waiting for something: the
/// main thread might be waiting for delayed work on another queue, so its run
/// loop can't be what starts that. Returns whether something was started, and
/// otherwise when to try again, if ever.
pub fn handle_other_queues(env: &mut Environment) -> (bool, Option<Instant>) {
    if state(env).delayed.is_empty() && state(env).sources.is_empty() {
        return (false, None);
    }
    if start_due_work(env, /* with_main: */ false) {
        return (true, None);
    }
    (false, next_due_work(env, /* with_main: */ false))
}

/// For use by [crate::frameworks::foundation::ns_run_loop]: run everything that
/// is waiting on the main queue. Returns the time at which this needs to be
/// called again at the latest, if any.
pub fn handle_main_queue(env: &mut Environment) -> Option<Instant> {
    let now = Instant::now();
    start_due_work(env, /* with_main: */ true);

    // Work added while handling this work has to wait for the next iteration,
    // so the app can still draw and handle events.
    let queue = dispatch_get_main_queue(env);
    let count = env.objc.borrow::<QueueHostObject>(queue).pending.len();
    for _ in 0..count {
        let host_obj = env.objc.borrow_mut::<QueueHostObject>(queue);
        if host_obj.suspend_count > 0 {
            break;
        }
        let Some(item) = host_obj.pending.pop_front() else {
            break;
        };
        run_item_with_pool(env, queue, item);
    }

    if !env
        .objc
        .borrow::<QueueHostObject>(queue)
        .pending
        .is_empty()
    {
        return Some(now);
    }
    next_due_work(env, /* with_main: */ true)
}

fn dispatch_work(env: &mut Environment, queue: id, work: Work, group: Option<id>) {
    enqueue(
        env,
        queue,
        WorkItem {
            work,
            group,
            semaphore: None,
        },
    )
}

/// Run some work on a queue and wait for it to finish.
fn dispatch_work_sync(env: &mut Environment, queue: id, work: Work) {
    let item = WorkItem {
        work,
        group: None,
        semaphore: None,
    };
    let host_obj = env.objc.borrow_mut::<QueueHostObject>(queue);
    match host_obj.kind {
        QueueKind::Concurrent => return run_item(env, queue, item),
        QueueKind::Main if env.current_thread == 0 => return run_item(env, queue, item),
        QueueKind::Serial
            if host_obj.workers == 0
                && host_obj.pending.is_empty()
                && host_obj.suspend_count <= 0 =>
        {
            // Avoid a pointless thread switch, just like the real thing.
            host_obj.workers = 1;
            run_item(env, queue, item);
            env.objc.borrow_mut::<QueueHostObject>(queue).workers = 0;
            return spawn_workers_if_needed(env, queue);
        }
        _ => (),
    }
    let semaphore = host_create_semaphore(env, 0);
    enqueue(
        env,
        queue,
        WorkItem {
            semaphore: Some(semaphore),
            ..item
        },
    );
    sem_wait(env, semaphore);
    host_destroy_semaphore(env, semaphore);
}

pub fn dispatch_async(env: &mut Environment, queue: id, block: id) {
    let block = _Block_copy(env, block);
    dispatch_work(env, queue, Work::Block(block), None)
}
fn dispatch_async_f(
    env: &mut Environment,
    queue: id,
    context: MutVoidPtr,
    function: GuestFunction,
) {
    dispatch_work(env, queue, Work::Function(function, context), None)
}
fn dispatch_sync(env: &mut Environment, queue: id, block: id) {
    let block = _Block_copy(env, block);
    dispatch_work_sync(env, queue, Work::Block(block))
}
fn dispatch_sync_f(env: &mut Environment, queue: id, context: MutVoidPtr, function: GuestFunction) {
    dispatch_work_sync(env, queue, Work::Function(function, context))
}
// TODO: barriers don't exclude other work on concurrent queues
fn dispatch_barrier_async(env: &mut Environment, queue: id, block: id) {
    dispatch_async(env, queue, block)
}
fn dispatch_barrier_sync(env: &mut Environment, queue: id, block: id) {
    dispatch_sync(env, queue, block)
}

fn dispatch_apply(env: &mut Environment, iterations: GuestUSize, _queue: id, block: id) {
    let function = invoke_fn(env, block);
    for i in 0..iterations {
        () = function.call_from_host(env, (block, i));
    }
}

// Time

fn now_ns(env: &Environment) -> u64 {
    // Offset to make sure this is never DISPATCH_TIME_NOW.
    env.startup_time.elapsed().as_nanos() as u64 + 1
}
fn dispatch_time(env: &mut Environment, when: DispatchTime, delta: i64) -> DispatchTime {
    if when == DISPATCH_TIME_FOREVER {
        return when;
    }
    let base = if when == DISPATCH_TIME_NOW {
        now_ns(env)
    } else {
        when
    };
    base.saturating_add_signed(delta).max(1)
}
fn dispatch_walltime(env: &mut Environment, _when: ConstVoidPtr, delta: i64) -> DispatchTime {
    dispatch_time(env, DISPATCH_TIME_NOW, delta)
}
/// Returns [None] for "forever".
fn to_instant(env: &Environment, when: DispatchTime) -> Option<Instant> {
    match when {
        DISPATCH_TIME_FOREVER => None,
        DISPATCH_TIME_NOW => Some(Instant::now()),
        _ => env
            .startup_time
            .checked_add(Duration::from_nanos(when - 1)),
    }
}

fn after(env: &mut Environment, when: DispatchTime, queue: id, work: Work) {
    let Some(when) = to_instant(env, when) else {
        return;
    };
    retain(env, queue);
    let item = WorkItem {
        work,
        group: None,
        semaphore: None,
    };
    state(env).delayed.push((when, queue, item));
}
/// For host code: run a block on the main queue after some delay.
pub fn after_delay(env: &mut Environment, delay: Duration, block: id) {
    let queue = dispatch_get_main_queue(env);
    let block = _Block_copy(env, block);
    let item = WorkItem {
        work: Work::Block(block),
        group: None,
        semaphore: None,
    };
    state(env)
        .delayed
        .push((Instant::now() + delay, queue, item));
}
fn dispatch_after(env: &mut Environment, when: DispatchTime, queue: id, block: id) {
    let block = _Block_copy(env, block);
    after(env, when, queue, Work::Block(block))
}
fn dispatch_after_f(
    env: &mut Environment,
    when: DispatchTime,
    queue: id,
    context: MutVoidPtr,
    function: GuestFunction,
) {
    after(env, when, queue, Work::Function(function, context))
}

// Once

fn once(env: &mut Environment, predicate: MutPtr<i32>, work: Work) {
    if env.mem.read(predicate) == !0 {
        return;
    }
    if !state(env).once_in_progress.insert(predicate) {
        while env.mem.read(predicate) != !0 {
            env.sleep(Duration::from_millis(1));
        }
        return;
    }
    match work {
        Work::Block(block) => call_block(env, block),
        Work::Function(function, context) => () = function.call_from_host(env, (context,)),
        Work::Message(..) => unreachable!(),
    }
    env.mem.write(predicate, !0);
    state(env).once_in_progress.remove(&predicate);
}
fn dispatch_once(env: &mut Environment, predicate: MutPtr<i32>, block: id) {
    once(env, predicate, Work::Block(block))
}
fn dispatch_once_f(
    env: &mut Environment,
    predicate: MutPtr<i32>,
    context: MutVoidPtr,
    function: GuestFunction,
) {
    once(env, predicate, Work::Function(function, context))
}

// Groups

pub fn dispatch_group_create(env: &mut Environment) -> id {
    let class = env.objc.get_known_class("OS_dispatch_group", &mut env.mem);
    env.objc.alloc_object(
        class,
        Box::new(GroupHostObject {
            count: 0,
            notify: Vec::new(),
        }),
        &mut env.mem,
    )
}
fn dispatch_group_enter(env: &mut Environment, group: id) {
    env.objc.borrow_mut::<GroupHostObject>(group).count += 1;
}
fn dispatch_group_leave(env: &mut Environment, group: id) {
    let host_obj = env.objc.borrow_mut::<GroupHostObject>(group);
    host_obj.count -= 1;
    assert!(host_obj.count >= 0, "Unbalanced dispatch_group_leave()");
    if host_obj.count == 0 {
        for (queue, item) in std::mem::take(&mut host_obj.notify) {
            enqueue(env, queue, item);
            release(env, queue);
        }
    }
}
pub fn dispatch_group_async(env: &mut Environment, group: id, queue: id, block: id) {
    dispatch_group_enter(env, group);
    retain(env, group);
    let block = _Block_copy(env, block);
    dispatch_work(env, queue, Work::Block(block), Some(group))
}
/// For host code: like `dispatch_group_async()` but for a message without
/// arguments.
pub fn group_async_message(
    env: &mut Environment,
    group: id,
    queue: id,
    object: id,
    sel: &'static str,
) {
    dispatch_group_enter(env, group);
    retain(env, group);
    retain(env, object);
    dispatch_work(env, queue, Work::Message(object, sel), Some(group))
}
fn dispatch_group_notify(env: &mut Environment, group: id, queue: id, block: id) {
    let block = _Block_copy(env, block);
    if env.objc.borrow::<GroupHostObject>(group).count == 0 {
        return dispatch_work(env, queue, Work::Block(block), None);
    }
    retain(env, queue);
    let item = WorkItem {
        work: Work::Block(block),
        group: None,
        semaphore: None,
    };
    env.objc
        .borrow_mut::<GroupHostObject>(group)
        .notify
        .push((queue, item));
}
/// Returns zero on success, or non-zero on timeout.
pub fn dispatch_group_wait(env: &mut Environment, group: id, timeout: DispatchTime) -> i32 {
    let deadline = to_instant(env, timeout);
    while env.objc.borrow::<GroupHostObject>(group).count != 0 {
        if deadline.is_some_and(|deadline| Instant::now() >= deadline) {
            return 49;
        }
        env.sleep(Duration::from_millis(1));
    }
    0
}

// Semaphores

fn dispatch_semaphore_create(env: &mut Environment, value: i32) -> id {
    if value < 0 {
        return nil;
    }
    let sem = host_create_semaphore(env, value as u32);
    let class = env
        .objc
        .get_known_class("OS_dispatch_semaphore", &mut env.mem);
    env.objc
        .alloc_object(class, Box::new(SemaphoreHostObject { sem }), &mut env.mem)
}
fn dispatch_semaphore_signal(env: &mut Environment, semaphore: id) -> i32 {
    let sem = env.objc.borrow::<SemaphoreHostObject>(semaphore).sem;
    sem_post(env, sem);
    0
}
/// Returns zero on success, or non-zero on timeout.
fn dispatch_semaphore_wait(env: &mut Environment, semaphore: id, timeout: DispatchTime) -> i32 {
    let sem = env.objc.borrow::<SemaphoreHostObject>(semaphore).sem;
    let Some(deadline) = to_instant(env, timeout) else {
        sem_wait(env, sem);
        return 0;
    };
    loop {
        if env.sem_decrement(sem, /* wait_on_lock: */ false) {
            return 0;
        }
        if Instant::now() >= deadline {
            return 49;
        }
        env.sleep(Duration::from_millis(1));
    }
}

// Suspension and sources

fn dispatch_suspend(env: &mut Environment, object: id) {
    if let Some(source) = as_source(env, object) {
        source.suspend_count += 1;
    } else {
        env.objc
            .borrow_mut::<QueueHostObject>(object)
            .suspend_count += 1;
    }
}
fn dispatch_resume(env: &mut Environment, object: id) {
    if let Some(source) = as_source(env, object) {
        source.suspend_count -= 1;
    } else {
        env.objc
            .borrow_mut::<QueueHostObject>(object)
            .suspend_count -= 1;
        spawn_workers_if_needed(env, object);
    }
}

fn as_source(env: &mut Environment, object: id) -> Option<&mut SourceHostObject> {
    let class = env.objc.get_known_class("OS_dispatch_source", &mut env.mem);
    if msg![env; object isKindOfClass:class] {
        Some(env.objc.borrow_mut(object))
    } else {
        None
    }
}

fn dispatch_source_create(
    env: &mut Environment,
    type_: ConstVoidPtr,
    handle: GuestUSize,
    mask: GuestUSize,
    queue: id,
) -> id {
    // TODO: source types other than timers and data never fire
    let queue = if queue == nil {
        dispatch_get_global_queue(env, 0, 0)
    } else {
        queue
    };
    retain(env, queue);
    let class = env.objc.get_known_class("OS_dispatch_source", &mut env.mem);
    env.objc.alloc_object(
        class,
        Box::new(SourceHostObject {
            queue,
            event_handler: nil,
            cancel_handler: nil,
            next: None,
            interval: None,
            suspend_count: 1,
            cancelled: false,
            handle,
            mask,
            is_or: env.mem.read(type_.cast::<u32>()) == 2,
            data: 0,
        }),
        &mut env.mem,
    )
}
fn dispatch_source_set_timer(
    env: &mut Environment,
    source: id,
    start: DispatchTime,
    interval: u64,
    _leeway: u64,
) {
    let next = to_instant(env, start);
    let host_obj = env.objc.borrow_mut::<SourceHostObject>(source);
    host_obj.next = next;
    host_obj.interval =
        (interval != DISPATCH_TIME_FOREVER).then(|| Duration::from_nanos(interval.max(1_000_000)));
    if !host_obj.cancelled && !state(env).sources.contains(&source) {
        retain(env, source);
        state(env).sources.push(source);
    }
}
fn dispatch_source_set_event_handler(env: &mut Environment, source: id, handler: id) {
    let handler = _Block_copy(env, handler);
    let host_obj = env.objc.borrow_mut::<SourceHostObject>(source);
    let old = std::mem::replace(&mut host_obj.event_handler, handler);
    _Block_release(env, old);
}
fn dispatch_source_set_cancel_handler(env: &mut Environment, source: id, handler: id) {
    let handler = _Block_copy(env, handler);
    let host_obj = env.objc.borrow_mut::<SourceHostObject>(source);
    let old = std::mem::replace(&mut host_obj.cancel_handler, handler);
    _Block_release(env, old);
}
fn dispatch_source_cancel(env: &mut Environment, source: id) {
    let host_obj = env.objc.borrow_mut::<SourceHostObject>(source);
    if std::mem::replace(&mut host_obj.cancelled, true) {
        return;
    }
    host_obj.next = None;
    let (queue, handler) = (
        host_obj.queue,
        std::mem::replace(&mut host_obj.cancel_handler, nil),
    );
    if handler != nil {
        dispatch_work(env, queue, Work::Block(handler), None);
    }
    let sources = &mut state(env).sources;
    if let Some(idx) = sources.iter().position(|&other| other == source) {
        sources.remove(idx);
        release(env, source);
    }
}
fn dispatch_source_testcancel(env: &mut Environment, source: id) -> i32 {
    env.objc.borrow::<SourceHostObject>(source).cancelled.into()
}

fn dispatch_source_merge_data(env: &mut Environment, source: id, value: GuestUSize) {
    let object = env.objc.borrow_mut::<SourceHostObject>(source);
    if object.is_or {
        object.data |= u64::from(value);
    } else {
        object.data += u64::from(value);
    }
    let (queue, handler) = (object.queue, object.event_handler);
    if !object.cancelled && handler != nil {
        let handler = _Block_copy(env, handler);
        dispatch_work(env, queue, Work::Block(handler), None);
    }
}
fn dispatch_source_get_data(env: &mut Environment, source: id) -> GuestUSize {
    let object = env.objc.borrow_mut::<SourceHostObject>(source);
    std::mem::take(&mut object.data) as u32
}
fn dispatch_source_get_handle(env: &mut Environment, source: id) -> GuestUSize {
    env.objc.borrow::<SourceHostObject>(source).handle
}
fn dispatch_source_get_mask(env: &mut Environment, source: id) -> GuestUSize {
    env.objc.borrow::<SourceHostObject>(source).mask
}
/// Queues are always active already.
fn dispatch_activate(env: &mut Environment, object: id) {
    if as_source(env, object).is_some_and(|source| source.suspend_count > 0) {
        dispatch_resume(env, object);
    }
}

// Undocumented benchmarking functions, returning the average time in ns.

fn dispatch_benchmark(env: &mut Environment, count: GuestUSize, block: id) -> u64 {
    let function = invoke_fn(env, block);
    dispatch_benchmark_f(env, count, block.cast(), function)
}
fn dispatch_benchmark_f(
    env: &mut Environment,
    count: GuestUSize,
    context: MutVoidPtr,
    function: GuestFunction,
) -> u64 {
    let start = Instant::now();
    for _ in 0..count {
        () = function.call_from_host(env, (context,));
    }
    (start.elapsed().as_nanos() / u128::from(count.max(1))) as u64
}

pub const CONSTANTS: ConstantExports = &[
    (
        "__dispatch_main_q",
        HostConstant::Custom(|env| dispatch_get_main_queue(env).cast().cast_const()),
    ),
    (
        "__dispatch_queue_attr_concurrent",
        HostConstant::Custom(|env| {
            let attr = env.mem.calloc(32);
            state(env).concurrent_attr = Some(attr);
            attr.cast_const()
        }),
    ),
    (
        "__dispatch_source_type_timer",
        HostConstant::Custom(|env| env.mem.calloc(32).cast_const()),
    ),
];

pub const FUNCTIONS: FunctionExports = &[
    export_c_func!(dispatch_get_main_queue()),
    export_c_func!(dispatch_get_global_queue(_, _)),
    export_c_func!(dispatch_get_current_queue()),
    export_c_func!(dispatch_queue_create(_, _)),
    export_c_func!(dispatch_queue_get_label(_)),
    export_c_func!(dispatch_set_target_queue(_, _)),
    export_c_func!(dispatch_retain(_)),
    export_c_func!(dispatch_release(_)),
    export_c_func!(dispatch_async(_, _)),
    export_c_func!(dispatch_async_f(_, _, _)),
    export_c_func!(dispatch_sync(_, _)),
    export_c_func!(dispatch_sync_f(_, _, _)),
    export_c_func!(dispatch_barrier_async(_, _)),
    export_c_func!(dispatch_barrier_sync(_, _)),
    export_c_func!(dispatch_apply(_, _, _)),
    export_c_func!(dispatch_time(_, _)),
    export_c_func!(dispatch_walltime(_, _)),
    export_c_func!(dispatch_after(_, _, _)),
    export_c_func!(dispatch_after_f(_, _, _, _)),
    export_c_func!(dispatch_once(_, _)),
    export_c_func!(dispatch_once_f(_, _, _)),
    export_c_func!(dispatch_group_create()),
    export_c_func!(dispatch_group_enter(_)),
    export_c_func!(dispatch_group_leave(_)),
    export_c_func!(dispatch_group_async(_, _, _)),
    export_c_func!(dispatch_group_notify(_, _, _)),
    export_c_func!(dispatch_group_wait(_, _)),
    export_c_func!(dispatch_semaphore_create(_)),
    export_c_func!(dispatch_semaphore_signal(_)),
    export_c_func!(dispatch_semaphore_wait(_, _)),
    export_c_func!(dispatch_suspend(_)),
    export_c_func!(dispatch_resume(_)),
    export_c_func!(dispatch_source_create(_, _, _, _)),
    export_c_func!(dispatch_source_set_timer(_, _, _, _)),
    export_c_func!(dispatch_source_set_event_handler(_, _)),
    export_c_func!(dispatch_source_set_cancel_handler(_, _)),
    export_c_func!(dispatch_source_cancel(_)),
    export_c_func!(dispatch_source_testcancel(_)),
    export_c_func!(dispatch_source_merge_data(_, _)),
    export_c_func!(dispatch_source_get_data(_)),
    export_c_func!(dispatch_source_get_handle(_)),
    export_c_func!(dispatch_source_get_mask(_)),
    export_c_func!(dispatch_activate(_)),
    export_c_func!(dispatch_benchmark(_, _)),
    export_c_func!(dispatch_benchmark_f(_, _, _)),
];
