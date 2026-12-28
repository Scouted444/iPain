/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */

use crate::dyld::{ConstantExports, HostConstant};
use crate::frameworks::foundation::{ns_string, NSInteger};
use crate::mem::MutPtr;
use crate::objc::{
    autorelease, id, msg, msg_class, nil, objc_classes, release, retain, ClassExports, HostObject, NSZonePtr,
};
use crate::Environment;

/// `NSString*`
pub type NSErrorDomain = id;

pub const NSCocoaErrorDomain: &str = "NSCocoaErrorDomain";
pub const NSOSStatusErrorDomain: &str = "NSOSStatusErrorDomain";

const NSLocalizedDescriptionKey: &str = "NSLocalizedDescriptionKey";
const NSLocalizedFailureReasonErrorKey: &str = "NSLocalizedFailureReasonErrorKey";

pub const NSFileReadNoSuchFileError: NSInteger = 260;

struct ErrorHostObject {
    domain: NSErrorDomain,
    code: NSInteger,
    user_info: id,
}
impl HostObject for ErrorHostObject {}

pub const CLASSES: ClassExports = objc_classes! {

(env, this, _cmd);

// TODO: Return errors in all methods that are supposed to do it.
@implementation NSError: NSObject

+ (id)allocWithZone:(NSZonePtr)_zone {
    let host_object = Box::new(ErrorHostObject {
        domain: nil,
        code: 0,
        user_info: nil
    });
    env.objc.alloc_object(this, host_object, &mut env.mem)
}

+ (id)errorWithDomain:(NSErrorDomain)domain
                 code:(NSInteger)code
             userInfo:(id)user_info {
    let new: id = msg![env; this alloc];
    let new: id = msg![env; new initWithDomain:domain code:code userInfo:user_info];
    autorelease(env, new)
}

- (id)initWithDomain:(NSErrorDomain)domain
                code:(NSInteger)code
            userInfo:(id)user_info {
    retain(env, domain);
    retain(env, user_info);
    let host_object = env.objc.borrow_mut::<ErrorHostObject>(this);
    host_object.domain = domain;
    host_object.code = code;
    host_object.user_info = user_info;
    this
}

- (id)localizedDescription {
    let user_info =  env.objc.borrow::<ErrorHostObject>(this).user_info;
    let key = ns_string::get_static_str(env, NSLocalizedDescriptionKey);
    let localized = msg![env; user_info objectForKey:key];
    if localized != nil {
        return localized;
    }
    let &ErrorHostObject{ domain, code, .. } = env.objc.borrow(this);
    let domain = ns_string::to_rust_string(env, domain);
    let error_str = format!("Error Domain={} Code={}", domain, code);
    // TODO: cache the result?
    let res = ns_string::from_rust_string(env, error_str);
    autorelease(env, res)
}

- (id)localizedFailureReason {
    let user_info =  env.objc.borrow::<ErrorHostObject>(this).user_info;
    let key = ns_string::get_static_str(env, NSLocalizedFailureReasonErrorKey);
    msg![env; user_info objectForKey:key]
}

- (())dealloc {
    let &ErrorHostObject{ domain, user_info, .. } = env.objc.borrow(this);
    release(env, domain);
    release(env, user_info);

    env.objc.dealloc_object(this, &mut env.mem);
}

- (NSInteger)code {
    env.objc.borrow::<ErrorHostObject>(this).code
}

@end

};

pub const CONSTANTS: ConstantExports = &[
    (
        "_NSLocalizedDescriptionKey",
        HostConstant::NSString(NSLocalizedDescriptionKey),
    ),
    (
        "_NSLocalizedFailureReasonErrorKey",
        HostConstant::NSString(NSLocalizedFailureReasonErrorKey),
    ),
    (
        "_NSCocoaErrorDomain",
        HostConstant::NSString(NSCocoaErrorDomain),
    ),
    (
        "_NSOSStatusErrorDomain",
        HostConstant::NSString(NSOSStatusErrorDomain),
    ),
];

/// Give an app an error of `NSCocoaErrorDomain`, if it wants one.
pub fn write_cocoa_error(env: &mut Environment, out_error: MutPtr<id>, code: NSInteger) {
    if out_error.is_null() {
        return;
    }
    let domain = super::ns_string::get_static_str(env, NSCocoaErrorDomain);
    let error: id = msg_class![env; NSError errorWithDomain:domain code:code userInfo:nil];
    env.mem.write(out_error, error);
}
pub const FILE_READ_UNKNOWN: NSInteger = 256;
pub const FILE_READ_NO_SUCH_FILE: NSInteger = 260;
pub const FILE_WRITE_UNKNOWN: NSInteger = 512;
pub const PROPERTY_LIST_READ_CORRUPT: NSInteger = 3840;
