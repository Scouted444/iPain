/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! `NSURLRequest and NSMutableURLRequest`.

use super::{ns_string, NSTimeInterval, NSUInteger};
use crate::frameworks::foundation::ns_string::to_rust_string;
use crate::objc::{
    autorelease, id, nil, objc_classes, release, Class, ClassExports, HostObject, NSZonePtr,
};
use crate::{msg, msg_class, Environment};

type NSURLRequestCachePolicy = NSUInteger;
const NSURLRequestUseProtocolCachePolicy: NSURLRequestCachePolicy = 0;

struct NSURLRequestHostObject {
    /// `NSURL*`
    url: id,
    cache_policy: NSURLRequestCachePolicy,
    timeout_interval: NSTimeInterval,
    // Request components
    /// `NSString*`
    http_method: id,
    /// `NSData*`
    http_body: id,
    // Header fields
    /// `NSDictionary*`
    http_header_fields: id,
}
impl HostObject for NSURLRequestHostObject {}

pub const CLASSES: ClassExports = objc_classes! {

(env, this, _cmd);

@implementation NSURLRequest: NSObject

+ (id)allocWithZone:(NSZonePtr)_zone {
    // TODO: this should be mutable _only_ in the subclass
    // TODO: fill default headers
    let http_header_fields: id = msg_class![env; NSMutableDictionary new];
    let host_object = Box::new(NSURLRequestHostObject {
        url: nil,
        cache_policy: NSURLRequestUseProtocolCachePolicy,
        timeout_interval: 60.0,
        http_method: ns_string::get_static_str(env, "GET"),
        http_body: nil,
        http_header_fields,
    });
    env.objc.alloc_object(this, host_object, &mut env.mem)
}

+ (id)requestWithURL:(id)url {
    msg![env; this requestWithURL:url
                      cachePolicy:NSURLRequestUseProtocolCachePolicy
                  timeoutInterval:60.0]
}

+ (id)requestWithURL:(id)url
         cachePolicy:(NSURLRequestCachePolicy)cache_policy
     timeoutInterval:(NSTimeInterval)timeout_interval {
    let new: id = msg![env; this alloc];
    let new: id = msg![env; new initWithURL:url
                                cachePolicy:cache_policy
                            timeoutInterval:timeout_interval];
    autorelease(env, new)
}

- (id)initWithURL:(id)url
        cachePolicy:(NSURLRequestCachePolicy)cache_policy
    timeoutInterval:(NSTimeInterval)timeout_interval {
    if url == nil {
        return nil;
    }
    let url_desc: id = msg![env; url description];
    log_dbg!(
        "[(NSURLRequest *){:?} initWithURL:{} cachePolicy:{} timeoutInterval:{}]",
        this,
        to_rust_string(env, url_desc),
        cache_policy,
        timeout_interval,
    );

    // Preserving old behaviour. Newer apps rely on always getting a request, and
    // it's what they do with it that fails.
    if !env.options.network_access && !crate::abi64::is_64bit() {
        log_dbg!(
            "Network access is disabled, [(NSURLRequest *){:?} initWithURL:{} cachePolicy:{} timeoutInterval:{}] -> nil",
            this,
            to_rust_string(env, url_desc),
            cache_policy,
            timeout_interval,
        );
        release(env, this);
        return nil;
    }

    let url_copy = msg![env; url copy];
    env.objc.borrow_mut::<NSURLRequestHostObject>(this).url = url_copy;
    env.objc.borrow_mut::<NSURLRequestHostObject>(this).cache_policy = cache_policy;
    env.objc.borrow_mut::<NSURLRequestHostObject>(this).timeout_interval = timeout_interval;

    this
}

- (id)initWithURL:(id)url {
    if url == nil {
        return nil;
    }
    let url_desc: id = msg![env; url description];
        log_dbg!(
        "[(NSURLRequest *){:?} initWithURL:{}]",
        this,
        to_rust_string(env, url_desc)
    );

    // Preserving old behaviour. Newer apps rely on always getting a request, and
    // it's what they do with it that fails.
    if !env.options.network_access && !crate::abi64::is_64bit() {
        log_dbg!(
            "Network access is disabled, [(NSURLRequest *){:?} initWithURL:{}] -> nil",
            this,
            to_rust_string(env, url_desc)
        );
        release(env, this);
        return nil;
    }

    let url_copy = msg![env; url copy];
    env.objc.borrow_mut::<NSURLRequestHostObject>(this).url = url_copy;
    env.objc.borrow_mut::<NSURLRequestHostObject>(this).cache_policy = NSURLRequestUseProtocolCachePolicy;
    env.objc.borrow_mut::<NSURLRequestHostObject>(this).timeout_interval = 60.0;

    this
}

- (id)URL {
    env.objc.borrow::<NSURLRequestHostObject>(this).url
}
- (id)HTTPMethod {
    env.objc.borrow::<NSURLRequestHostObject>(this).http_method
}
- (NSURLRequestCachePolicy)cachePolicy {
    env.objc.borrow::<NSURLRequestHostObject>(this).cache_policy
}
- (NSTimeInterval)timeoutInterval {
    env.objc.borrow::<NSURLRequestHostObject>(this).timeout_interval
}
- (id)allHTTPHeaderFields {
    let fields = env.objc.borrow::<NSURLRequestHostObject>(this).http_header_fields;
    msg_class![env; NSDictionary dictionaryWithDictionary:fields]
}
- (id)valueForHTTPHeaderField:(id)field { // NSString *
    let field = existing_field(env, this, field);
    let fields = env.objc.borrow::<NSURLRequestHostObject>(this).http_header_fields;
    msg![env; fields objectForKey:field]
}
- (id)HTTPBody {
    env.objc.borrow::<NSURLRequestHostObject>(this).http_body
}

// NSCopying implementation. Unlike with most other classes, copies of mutable
// requests are mutable too, and Swift relies on that.
- (id)copyWithZone:(NSZonePtr)_zone {
    let class: Class = msg![env; this class];
    copy_request(env, this, class)
}

// NSMutableCopying implementation
- (id)mutableCopyWithZone:(NSZonePtr)_zone {
    let class = env.objc.get_known_class("NSMutableURLRequest", &mut env.mem);
    copy_request(env, this, class)
}

- (())dealloc {
    log_dbg!("[(NSURLRequest*){:?} dealloc]", this);
    let &NSURLRequestHostObject {
        url,
        http_method,
        http_body,
        http_header_fields,
        ..
    } = env.objc.borrow(this);
    release(env, url);
    release(env, http_method);
    release(env, http_body);
    release(env, http_header_fields);
    env.objc.dealloc_object(this, &mut env.mem)
}

@end

@implementation NSMutableURLRequest: NSURLRequest

- (())setCachePolicy:(NSURLRequestCachePolicy)cache_policy {
    env.objc.borrow_mut::<NSURLRequestHostObject>(this).cache_policy = cache_policy;
}

- (())setHTTPMethod:(id)http_method { // NSString *
    let http_method_copy = msg![env; http_method copy];

    let host_obj = env.objc.borrow_mut::<NSURLRequestHostObject>(this);
    let old_http_method = std::mem::replace(&mut host_obj.http_method, http_method_copy);
    release(env, old_http_method);
    // No need to retain http_method as we made a copy
}

- (())setHTTPBody:(id)http_body { // NSData *
    let http_body_copy = msg![env; http_body copy];

    let host_obj = env.objc.borrow_mut::<NSURLRequestHostObject>(this);
    let old_http_body = std::mem::replace(&mut host_obj.http_body, http_body_copy);
    release(env, old_http_body);
    // No need to retain http_body as we made a copy
}

- (())setURL:(id)url { // NSURL *
    let url_copy = msg![env; url copy];

    let host_obj = env.objc.borrow_mut::<NSURLRequestHostObject>(this);
    let old_url = std::mem::replace(&mut host_obj.url, url_copy);
    release(env, old_url);
    // No need to retain url_copy as we made a copy
}

- (())setTimeoutInterval:(NSTimeInterval)interval {
    env.objc.borrow_mut::<NSURLRequestHostObject>(this).timeout_interval = interval;
}

- (())setAllHTTPHeaderFields:(id)new { // NSDictionary *
    let fields = env.objc.borrow::<NSURLRequestHostObject>(this).http_header_fields;
    () = msg![env; fields removeAllObjects];
    if new != nil {
        () = msg![env; fields addEntriesFromDictionary:new];
    }
}

- (())setValue:(id)value // NSString *
    forHTTPHeaderField:(id)field { // NSString *
    if field == nil {
        return;
    }
    let field = existing_field(env, this, field);
    let fields = env.objc.borrow::<NSURLRequestHostObject>(this).http_header_fields;
    if value == nil {
        () = msg![env; fields removeObjectForKey:field];
    } else {
        () = msg![env; fields setObject:value forKey:field];
    }
}

- (())addValue:(id)value // NSString *
    forHTTPHeaderField:(id)field { // NSString *
    let old: id = msg![env; this valueForHTTPHeaderField:field];
    let value = if old == nil {
        value
    } else {
        let (old, value) = (to_rust_string(env, old), to_rust_string(env, value));
        let both = ns_string::from_rust_string(env, format!("{old},{value}"));
        crate::objc::autorelease(env, both)
    };
    msg![env; this setValue:value forHTTPHeaderField:field]
}

@end

};

fn copy_request(env: &mut Environment, request: id, class: Class) -> id {
    let &NSURLRequestHostObject {
        url,
        cache_policy,
        timeout_interval,
        http_method,
        http_body,
        http_header_fields,
    } = env.objc.borrow(request);
    let new: id = msg![env; class alloc];
    let url: id = msg![env; url copy];
    let http_method: id = msg![env; http_method copy];
    let http_body: id = msg![env; http_body copy];
    let new_fields = env
        .objc
        .borrow::<NSURLRequestHostObject>(new)
        .http_header_fields;
    () = msg![env; new_fields addEntriesFromDictionary:http_header_fields];
    // What was there before is a string that never goes away.
    let host_obj = env.objc.borrow_mut::<NSURLRequestHostObject>(new);
    host_obj.url = url;
    host_obj.cache_policy = cache_policy;
    host_obj.timeout_interval = timeout_interval;
    host_obj.http_method = http_method;
    host_obj.http_body = http_body;
    new
}

/// Names of header fields don't depend on upper and lower case. Get the name
/// that is in use already, if there's one.
fn existing_field(env: &mut Environment, request: id, field: id) -> id {
    let fields = env
        .objc
        .borrow::<NSURLRequestHostObject>(request)
        .http_header_fields;
    let wanted = to_rust_string(env, field).to_lowercase();
    let keys: id = msg![env; fields allKeys];
    let count: NSUInteger = msg![env; keys count];
    for i in 0..count {
        let key: id = msg![env; keys objectAtIndex:i];
        if to_rust_string(env, key).to_lowercase() == wanted {
            return key;
        }
    }
    field
}
