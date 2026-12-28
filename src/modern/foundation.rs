/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! Foundation additions: literals, subscripting, block-based enumeration etc.

use crate::abi64::LongValue;
use crate::abi::CallFromHost;
use crate::frameworks::foundation::{ns_array, ns_string, NSInteger, NSRange, NSUInteger};
use crate::libc::dispatch;
use crate::frameworks::foundation::NSNotFound;
use crate::mem::{ConstPtr, MutPtr, MutVoidPtr};
use crate::objc::blocks::{call_block, invoke_fn, _Block_copy, _Block_release};
use crate::objc::{
    autorelease, id, msg, msg_class, nil, objc_classes, release, retain, ClassExports, HostObject,
    ObjC,
};
use crate::Environment;

/// Invoke a `^(id obj, NSUInteger idx, BOOL *stop)` block for every element of
/// an array or array-like list.
fn enumerate(env: &mut Environment, objects: Vec<id>, reverse: bool, block: id) {
    let function = invoke_fn(env, block);
    let stop: MutPtr<bool> = env.mem.alloc_and_write(false);
    let count = objects.len();
    for i in 0..count {
        let i = if reverse { count - 1 - i } else { i };
        () = function.call_from_host(env, (block, objects[i], i as NSUInteger, stop));
        if env.mem.read(stop) {
            break;
        }
    }
    env.mem.free(stop.cast());
}

/// Swift has its own strings, arrays, dictionaries and sets, which are
/// subclasses of the ones in here but only have the most important methods.
/// This turns them into normal ones, and returns everything else unchanged.
pub fn host_copy(env: &mut Environment, object: id) -> id {
    if object == nil {
        return object;
    }
    if let Some(host_object) = env.objc.get_host_object(object) {
        // Subclasses in the app have their own storage, so there's nothing in here.
        if !host_object.as_any().is::<crate::objc::TrivialHostObject>() {
            return object;
        }
    }
    let class = ObjC::read_isa(object, &env.mem);
    let mut is_a = |name: &str| {
        let wanted = env.objc.get_known_class(name, &mut env.mem);
        env.objc.get_host_object(class).is_some() && env.objc.class_is_subclass_of(class, wanted)
    };
    if is_a("NSString") {
        let length: NSUInteger = msg![env; object length];
        let buffer: MutPtr<u16> = env.mem.alloc(length * 2 + 2).cast();
        let range = NSRange {
            location: 0,
            length,
        };
        () = msg![env; object getCharacters:buffer range:range];
        let units = (0..length).map(|i| env.mem.read(buffer + i)).collect();
        env.mem.free(buffer.cast());
        let string = ns_string::from_u16_vec(env, units);
        autorelease(env, string)
    } else if is_a("NSArray") {
        let items = array_to_vec(env, object);
        vec_to_array(env, items)
    } else if is_a("NSDictionary") {
        let keys = enumerator_to_vec(env, object, "keyEnumerator");
        let res: id = msg_class![env; NSMutableDictionary dictionary];
        for key in keys {
            let value: id = msg![env; object objectForKey:key];
            () = msg![env; res setObject:value forKey:key];
        }
        res
    } else if is_a("NSSet") {
        let items = enumerator_to_vec(env, object, "objectEnumerator");
        let res: id = msg_class![env; NSMutableSet set];
        for item in items {
            () = msg![env; res addObject:item];
        }
        res
    } else {
        object
    }
}
fn enumerator_to_vec(env: &mut Environment, object: id, method: &str) -> Vec<id> {
    let selector = env
        .objc
        .register_host_selector(method.to_string(), &mut env.mem);
    let enumerator: id = crate::objc::msg_send(env, (object, selector));
    let mut items = Vec::new();
    loop {
        let item: id = msg![env; enumerator nextObject];
        if item == nil {
            return items;
        }
        items.push(item);
    }
}

/// Get the elements of an `NSArray*`. The references are not retained.
pub fn array_to_vec(env: &mut Environment, array: id) -> Vec<id> {
    let count: NSUInteger = msg![env; array count];
    (0..count)
        .map(|i| msg![env; array objectAtIndex:i])
        .collect()
}

/// Turn some borrowed references into an autoreleased `NSArray*`.
pub fn vec_to_array(env: &mut Environment, objects: Vec<id>) -> id {
    for &object in &objects {
        retain(env, object);
    }
    let array = ns_array::from_vec(env, objects);
    autorelease(env, array)
}

/// Sort using a `^NSComparisonResult(id a, id b)` block. This is a merge sort,
/// so it tolerates inconsistent comparators, unlike Rust's.
fn sort_with_block(env: &mut Environment, mut objects: Vec<id>, block: id) -> Vec<id> {
    if objects.len() < 2 {
        return objects;
    }
    let right = objects.split_off(objects.len() / 2);
    let left = sort_with_block(env, objects, block);
    let right = sort_with_block(env, right, block);
    let function = invoke_fn(env, block);

    let mut res = Vec::with_capacity(left.len() + right.len());
    let (mut left, mut right) = (left.into_iter().peekable(), right.into_iter().peekable());
    while let (Some(&a), Some(&b)) = (left.peek(), right.peek()) {
        let order: NSInteger = function.call_from_host(env, (block, a, b));
        res.push(if order <= 0 {
            left.next().unwrap()
        } else {
            right.next().unwrap()
        });
    }
    res.extend(left);
    res.extend(right);
    res
}

fn sort_with_descriptors(env: &mut Environment, objects: Vec<id>, descriptors: id) -> Vec<id> {
    let descriptors = array_to_vec(env, descriptors);
    fn inner(env: &mut Environment, mut objects: Vec<id>, descriptors: &[id]) -> Vec<id> {
        if objects.len() < 2 {
            return objects;
        }
        let right = objects.split_off(objects.len() / 2);
        let left = inner(env, objects, descriptors);
        let right = inner(env, right, descriptors);
        let mut res = Vec::with_capacity(left.len() + right.len());
        let (mut left, mut right) = (left.into_iter().peekable(), right.into_iter().peekable());
        while let (Some(&a), Some(&b)) = (left.peek(), right.peek()) {
            let mut order: NSInteger = 0;
            for &descriptor in descriptors {
                order = msg![env; descriptor compareObject:a toObject:b];
                if order != 0 {
                    break;
                }
            }
            res.push(if order <= 0 {
                left.next().unwrap()
            } else {
                right.next().unwrap()
            });
        }
        res.extend(left);
        res.extend(right);
        res
    }
    inner(env, objects, &descriptors)
}

fn replace_contents(env: &mut Environment, array: id, objects: Vec<id>) {
    for &object in &objects {
        retain(env, object);
    }
    () = msg![env; array removeAllObjects];
    for object in objects {
        () = msg![env; array addObject:object];
        release(env, object);
    }
}

fn number_with_long(env: &mut Environment, LongValue(value): LongValue) -> id {
    if let Ok(value) = i32::try_from(value) {
        msg_class![env; NSNumber numberWithInt:value]
    } else {
        msg_class![env; NSNumber numberWithLongLong:value]
    }
}
fn number_with_unsigned_long(env: &mut Environment, LongValue(value): LongValue) -> id {
    if !crate::abi64::is_64bit() {
        msg_class![env; NSNumber numberWithUnsignedInt:(value as u32)]
    } else if let Ok(value) = i32::try_from(value) {
        msg_class![env; NSNumber numberWithInt:value]
    } else {
        msg_class![env; NSNumber numberWithUnsignedLongLong:(value as u64)]
    }
}

pub const EXTENSIONS: ClassExports = objc_classes! {

(env, this, _cmd);

@implementation NSObject: NSObject

+ (bool)conformsToProtocol:(id)protocol {
    crate::objc::runtime::conforms_to_protocol(env, this, protocol.cast().cast_const())
}
- (bool)conformsToProtocol:(id)protocol {
    let class = crate::objc::ObjC::read_isa(this, &env.mem);
    crate::objc::runtime::conforms_to_protocol(env, class, protocol.cast().cast_const())
}

@end

@implementation NSArray: NSObject

- (id)objectAtIndexedSubscript:(NSUInteger)idx {
    msg![env; this objectAtIndex:idx]
}

- (())enumerateObjectsUsingBlock:(id)block {
    let objects = array_to_vec(env, this);
    enumerate(env, objects, false, block)
}
- (())enumerateObjectsWithOptions:(NSUInteger)options usingBlock:(id)block {
    let objects = array_to_vec(env, this);
    enumerate(env, objects, options & 2 != 0, block)
}
- (NSUInteger)indexOfObjectPassingTest:(id)block {
    let function = invoke_fn(env, block);
    let stop: MutPtr<bool> = env.mem.alloc_and_write(false);
    let mut res = 0x7fffffff; // NSNotFound
    for (i, object) in array_to_vec(env, this).into_iter().enumerate() {
        let i = i as NSUInteger;
        if function.call_from_host(env, (block, object, i, stop)) {
            res = i;
            break;
        }
        if env.mem.read(stop) {
            break;
        }
    }
    env.mem.free(stop.cast());
    res
}
- (NSUInteger)indexOfObjectIdenticalTo:(id)object {
    array_to_vec(env, this)
        .into_iter()
        .position(|other| other == object)
        .map_or(0x7fffffff, |i| i as NSUInteger)
}
- (id)sortedArrayUsingComparator:(id)block {
    let objects = array_to_vec(env, this);
    let objects = sort_with_block(env, objects, block);
    vec_to_array(env, objects)
}
- (id)sortedArrayUsingDescriptors:(id)descriptors {
    let objects = array_to_vec(env, this);
    let objects = sort_with_descriptors(env, objects, descriptors);
    vec_to_array(env, objects)
}
- (id)arrayByAddingObject:(id)object {
    let mut objects = array_to_vec(env, this);
    objects.push(object);
    vec_to_array(env, objects)
}
- (id)arrayByAddingObjectsFromArray:(id)other {
    let mut objects = array_to_vec(env, this);
    objects.extend(array_to_vec(env, other));
    vec_to_array(env, objects)
}
- (id)firstObject {
    let count: NSUInteger = msg![env; this count];
    if count == 0 { nil } else { msg![env; this objectAtIndex:0u32] }
}

@end

@implementation NSMutableArray: NSArray

- (())setObject:(id)object atIndexedSubscript:(NSUInteger)idx {
    let count: NSUInteger = msg![env; this count];
    if idx == count {
        msg![env; this addObject:object]
    } else {
        msg![env; this replaceObjectAtIndex:idx withObject:object]
    }
}
- (())sortUsingComparator:(id)block {
    let objects = array_to_vec(env, this);
    let objects = sort_with_block(env, objects, block);
    replace_contents(env, this, objects)
}
- (())sortUsingDescriptors:(id)descriptors {
    let objects = array_to_vec(env, this);
    let objects = sort_with_descriptors(env, objects, descriptors);
    replace_contents(env, this, objects)
}
- (())exchangeObjectAtIndex:(NSUInteger)a withObjectAtIndex:(NSUInteger)b {
    let mut objects = array_to_vec(env, this);
    objects.swap(a as usize, b as usize);
    replace_contents(env, this, objects)
}
- (())setArray:(id)other {
    let objects = array_to_vec(env, other);
    replace_contents(env, this, objects)
}

@end

@implementation NSDictionary: NSObject

+ (id)dictionaryWithObjects:(ConstPtr<id>)objects
                    forKeys:(ConstPtr<id>)keys
                      count:(NSUInteger)count {
    let dict: id = msg_class![env; NSMutableDictionary dictionaryWithCapacity:count];
    for i in 0..count {
        let (object, key) = (env.mem.read(objects + i), env.mem.read(keys + i));
        () = msg![env; dict setObject:object forKey:key];
    }
    let res: id = msg![env; this alloc];
    let res: id = msg![env; res initWithDictionary:dict];
    autorelease(env, res)
}

- (id)objectForKeyedSubscript:(id)key {
    msg![env; this objectForKey:key]
}
- (id)allValues {
    let keys: id = msg![env; this allKeys];
    let values = array_to_vec(env, keys)
        .into_iter()
        .map(|key| msg![env; this objectForKey:key])
        .collect();
    vec_to_array(env, values)
}
- (())enumerateKeysAndObjectsUsingBlock:(id)block {
    let function = invoke_fn(env, block);
    let stop: MutPtr<bool> = env.mem.alloc_and_write(false);
    let keys: id = msg![env; this allKeys];
    for key in array_to_vec(env, keys) {
        let object: id = msg![env; this objectForKey:key];
        () = function.call_from_host(env, (block, key, object, stop));
        if env.mem.read(stop) {
            break;
        }
    }
    env.mem.free(stop.cast());
}

@end

@implementation NSMutableDictionary: NSDictionary

- (())setObject:(id)object forKeyedSubscript:(id)key {
    if object == nil {
        msg![env; this removeObjectForKey:key]
    } else {
        msg![env; this setObject:object forKey:key]
    }
}
- (())removeObjectsForKeys:(id)keys {
    for key in array_to_vec(env, keys) {
        () = msg![env; this removeObjectForKey:key];
    }
}

@end

@implementation NSSet: NSObject

- (())enumerateObjectsUsingBlock:(id)block {
    // `^(id obj, BOOL *stop)`, unlike arrays
    let function = invoke_fn(env, block);
    let stop: MutPtr<bool> = env.mem.alloc_and_write(false);
    let objects: id = msg![env; this allObjects];
    for object in array_to_vec(env, objects) {
        () = function.call_from_host(env, (block, object, stop));
        if env.mem.read(stop) {
            break;
        }
    }
    env.mem.free(stop.cast());
}

@end

@implementation NSNumber: NSValue

+ (id)numberWithLong:(LongValue)value {
    number_with_long(env, value)
}
+ (id)numberWithInteger:(LongValue)value {
    number_with_long(env, value)
}
+ (id)numberWithUnsignedLong:(LongValue)value {
    number_with_unsigned_long(env, value)
}
+ (id)numberWithUnsignedInteger:(LongValue)value {
    number_with_unsigned_long(env, value)
}
- (LongValue)longValue {
    LongValue(msg![env; this longLongValue])
}
- (LongValue)integerValue {
    LongValue(msg![env; this longLongValue])
}
- (LongValue)unsignedLongValue {
    let value: u64 = msg![env; this unsignedLongLongValue];
    LongValue(value as i64)
}
- (LongValue)unsignedIntegerValue {
    let value: u64 = msg![env; this unsignedLongLongValue];
    LongValue(value as i64)
}

@end

@implementation NSUserDefaults: NSObject

- (id)objectForKeyedSubscript:(id)key {
    msg![env; this objectForKey:key]
}
- (())setObject:(id)object forKeyedSubscript:(id)key {
    msg![env; this setObject:object forKey:key]
}

@end

@implementation NSString: NSObject

- (bool)containsString:(id)other { // iOS 8
    let this_str = ns_string::to_rust_string(env, this);
    let other_str = ns_string::to_rust_string(env, other);
    this_str.contains(&*other_str)
}
- (id)capitalizedString {
    let mut res = String::new();
    let mut start_of_word = true;
    for c in ns_string::to_rust_string(env, this).chars() {
        if start_of_word {
            res.extend(c.to_uppercase());
        } else {
            res.extend(c.to_lowercase());
        }
        start_of_word = c.is_whitespace();
    }
    let res = ns_string::from_rust_string(env, res);
    autorelease(env, res)
}

@end

@implementation NSMutableString: NSString

- (())insertString:(id)other atIndex:(NSUInteger)idx {
    let head: id = msg![env; this substringToIndex:idx];
    let tail: id = msg![env; this substringFromIndex:idx];
    let res: id = msg![env; head stringByAppendingString:other];
    let res: id = msg![env; res stringByAppendingString:tail];
    msg![env; this setString:res]
}

@end

@implementation NSNotificationCenter: NSObject

- (id)addObserverForName:(id)name
                  object:(id)object
                   queue:(id)_queue
              usingBlock:(id)block {
    // TODO: use queue
    let observer: id = msg_class![env; _ipain_BlockObserver new];
    let block = _Block_copy(env, block);
    env.objc.borrow_mut::<BlockObserverHostObject>(observer).block = block;
    let sel = env.objc.lookup_selector("_ipain_handleNotification:").unwrap();
    () = msg![env; this addObserver:observer selector:sel name:name object:object];
    // The center keeps the observer alive until it is removed. We don't get to
    // know when that happens, so it is leaked, which is harmless.
    observer
}

@end

};

#[derive(Default)]
struct BlockObserverHostObject {
    block: id,
}
impl HostObject for BlockObserverHostObject {}

struct BlockOperationHostObject {
    block: id,
}
impl HostObject for BlockOperationHostObject {}

struct OperationQueueHostObject {
    queue: id,
    group: id,
}
impl HostObject for OperationQueueHostObject {}

struct SortDescriptorHostObject {
    key: id,
    ascending: bool,
}
impl HostObject for SortDescriptorHostObject {}

pub const CLASSES: ClassExports = objc_classes! {

(env, this, _cmd);

@implementation _ipain_BlockObserver: NSObject

+ (id)allocWithZone:(crate::objc::NSZonePtr)_zone {
    env.objc.alloc_object(this, Box::<BlockObserverHostObject>::default(), &mut env.mem)
}
- (())_ipain_handleNotification:(id)notification {
    let block = env.objc.borrow::<BlockObserverHostObject>(this).block;
    () = invoke_fn(env, block).call_from_host(env, (block, notification));
}

@end

@implementation NSSortDescriptor: NSObject

+ (id)allocWithZone:(crate::objc::NSZonePtr)_zone {
    let host_object = Box::new(SortDescriptorHostObject { key: nil, ascending: true });
    env.objc.alloc_object(this, host_object, &mut env.mem)
}
+ (id)sortDescriptorWithKey:(id)key ascending:(bool)ascending {
    let res: id = msg![env; this alloc];
    let res: id = msg![env; res initWithKey:key ascending:ascending];
    autorelease(env, res)
}
- (id)initWithKey:(id)key ascending:(bool)ascending {
    let key: id = msg![env; key copy];
    *env.objc.borrow_mut(this) = SortDescriptorHostObject { key, ascending };
    this
}
- (())dealloc {
    let key = env.objc.borrow::<SortDescriptorHostObject>(this).key;
    release(env, key);
    env.objc.dealloc_object(this, &mut env.mem)
}
- (NSInteger)compareObject:(id)a toObject:(id)b {
    let &SortDescriptorHostObject { key, ascending } = env.objc.borrow(this);
    let (a, b): (id, id) = if key == nil {
        (a, b)
    } else {
        (msg![env; a valueForKey:key], msg![env; b valueForKey:key])
    };
    let res: NSInteger = match (a == nil, b == nil) {
        (true, true) => 0,
        (true, false) => -1,
        (false, true) => 1,
        (false, false) => msg![env; a compare:b],
    };
    if ascending { res } else { -res }
}

@end

@implementation NSOperation: NSObject

- (())start { msg![env; this main] }
- (())main {}
- (bool)isCancelled { false }
- (())cancel {}

@end

@implementation NSBlockOperation: NSOperation

+ (id)allocWithZone:(crate::objc::NSZonePtr)_zone {
    let host_object = Box::new(BlockOperationHostObject { block: nil });
    env.objc.alloc_object(this, host_object, &mut env.mem)
}
+ (id)blockOperationWithBlock:(id)block {
    let res: id = msg![env; this new];
    let block = _Block_copy(env, block);
    env.objc.borrow_mut::<BlockOperationHostObject>(res).block = block;
    autorelease(env, res)
}
- (())main {
    let block = env.objc.borrow::<BlockOperationHostObject>(this).block;
    call_block(env, block)
}
- (())dealloc {
    let block = env.objc.borrow::<BlockOperationHostObject>(this).block;
    _Block_release(env, block);
    env.objc.dealloc_object(this, &mut env.mem)
}

@end

@implementation NSOperationQueue: NSObject

+ (id)allocWithZone:(crate::objc::NSZonePtr)_zone {
    let host_object = Box::new(OperationQueueHostObject { queue: nil, group: nil });
    env.objc.alloc_object(this, host_object, &mut env.mem)
}
+ (id)mainQueue {
    if let Some(queue) = env.framework_state.modern.view.main_operation_queue {
        return queue;
    }
    let res: id = msg![env; this new];
    let queue = dispatch::dispatch_get_main_queue(env);
    env.objc.borrow_mut::<OperationQueueHostObject>(res).queue = queue;
    env.framework_state.modern.view.main_operation_queue = Some(res);
    res
}
- (id)init {
    let queue = dispatch::dispatch_get_global_queue(env, 0, 0);
    let group = dispatch::dispatch_group_create(env);
    *env.objc.borrow_mut(this) = OperationQueueHostObject { queue, group };
    this
}
- (())dealloc {
    let group = env.objc.borrow::<OperationQueueHostObject>(this).group;
    release(env, group);
    env.objc.dealloc_object(this, &mut env.mem)
}
- (())setMaxConcurrentOperationCount:(NSInteger)count {
    if count == 1 {
        let queue = dispatch::dispatch_queue_create(env, ConstPtr::null(), MutPtr::null());
        env.objc.borrow_mut::<OperationQueueHostObject>(this).queue = queue;
    }
}
- (())setName:(id)_name {}
- (())addOperationWithBlock:(id)block {
    let &OperationQueueHostObject { queue, group } = env.objc.borrow(this);
    dispatch::dispatch_group_async(env, group, queue, block)
}
- (())addOperation:(id)operation {
    let &OperationQueueHostObject { queue, group } = env.objc.borrow(this);
    dispatch::group_async_message(env, group, queue, operation, "start")
}
- (())waitUntilAllOperationsAreFinished {
    let group = env.objc.borrow::<OperationQueueHostObject>(this).group;
    dispatch::dispatch_group_wait(env, group, !0);
}
- (())cancelAllOperations {}

@end

};

/// Implementation of `rangeOfString:options:` for regular expressions
pub fn search_regular_expression(
    env: &mut Environment,
    string: id,
    pattern: id,
    options: NSUInteger,
) -> NSRange {
    let expression: id = msg_class![env; NSRegularExpression regularExpressionWithPattern:pattern options:options error:(MutVoidPtr::null())];
    if expression == nil {
        return NSRange {
            location: NSNotFound as NSUInteger,
            length: 0,
        };
    }
    let length: NSUInteger = msg![env; string length];
    let range = NSRange {
        location: 0,
        length,
    };
    msg![env; expression rangeOfFirstMatchInString:string options:0u32 range:range]
}

/// Implementation of
/// `stringByReplacingOccurrencesOfString:withString:options:range:` for regular
/// expressions
pub fn replace_regular_expression(
    env: &mut Environment,
    string: id,
    pattern: id,
    template: id,
    options: NSUInteger,
) -> id {
    let expression: id = msg_class![env; NSRegularExpression regularExpressionWithPattern:pattern options:options error:(MutVoidPtr::null())];
    if expression == nil {
        return string;
    }
    let length: NSUInteger = msg![env; string length];
    let range = NSRange {
        location: 0,
        length,
    };
    msg![env; expression stringByReplacingMatchesInString:string options:0u32 range:range withTemplate:template]
}
