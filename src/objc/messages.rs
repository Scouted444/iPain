/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! Handling of Objective-C messaging (`objc_msgSend` and friends).
//!
//! Resources:
//! - Apple's [Objective-C Runtime Programming Guide](https://developer.apple.com/library/archive/documentation/Cocoa/Conceptual/ObjCRuntimeGuide/Articles/ocrtHowMessagingWorks.html)
//! - [Apple's documentation of `objc_msgSend`](https://developer.apple.com/documentation/objectivec/1456712-objc_msgsend)
//! - Mike Ash's [objc_msgSend's New Prototype](https://www.mikeash.com/pyblog/objc_msgsends-new-prototype.html)
//! - Peter Steinberger's [Calling Super at Runtime in Swift](https://steipete.com/posts/calling-super-at-runtime/) explains `objc_msgSendSuper2`

use super::{id, nil, Class, ObjC, IMP, SEL};
use crate::abi::{CallFromHost, GuestRet};
use crate::abi64::{guest_address, is_64bit};
use crate::environment::ThreadId;
use crate::libc::pthread::cond::{
    pthread_cond_broadcast, pthread_cond_destroy, pthread_cond_init, pthread_cond_t,
    pthread_cond_wait,
};
use crate::libc::pthread::mutex::{
    pthread_mutex_destroy, pthread_mutex_init, pthread_mutex_lock, pthread_mutex_t,
    pthread_mutex_unlock,
};
use crate::mem::{stride_of, ConstPtr, MutPtr, MutVoidPtr, SafeRead};
use crate::objc::classes::InitializationStatus;
use crate::Environment;
use std::any::TypeId;

pub(super) struct ThreadInitializer {
    mutex: MutPtr<pthread_mutex_t>,
    cond: MutPtr<pthread_cond_t>,
    tid: ThreadId,
    waiters: u32,
}

fn maybe_initialize_class(env: &mut Environment, receiver: id) {
    // Blocks don't have a host object.
    let Some(class_host_object) = env.objc.get_host_object(receiver) else {
        return;
    };
    let Some(&super::ClassHostObject {
        superclass,
        is_metaclass,
        is_initialized,
        ..
    }) = class_host_object.as_any().downcast_ref()
    else {
        // If it's here, there's one of two cases:
        //
        // 1: The receiver is an instance. The class should then have already
        // called +initialize since you need to call +alloc to create an
        // instance (this also needs to be upheld for instances created with
        // class_createInstance(), whenever we implement that)
        //
        // 2: The reciever is a fake/unimplemented class. There's no reason to
        // send +initialize to those, so we don't bother.
        return;
    };

    if !is_metaclass {
        super::classes::finish_swift_class(env, receiver);
    }

    if is_metaclass || is_initialized == InitializationStatus::Initialized {
        // On the offchance that this is a metaclass, we don't need to send
        // +initialize to it. We also don't need to send it if the class is
        // already initialized.
        return;
    }

    // This class is not initialized, but there might be classes above it in the
    // hierarchy that also need to be checked, so check those first.
    if !superclass.is_null() {
        maybe_initialize_class(env, superclass);
    }

    if is_initialized == InitializationStatus::Initializing {
        env.objc
            .initializer_threads
            .get_mut(&receiver)
            .unwrap()
            .waiters += 1;
        let ThreadInitializer {
            mutex, cond, tid, ..
        } = *env.objc.initializer_threads.get(&receiver).unwrap();

        // The current thread is already initializing, so let it call other
        // messages while it does so.
        if tid == env.current_thread {
            return;
        }

        // We are waiting for another thread to initialize, wait for it to
        // broadcast that it has finished.
        pthread_mutex_lock(env, mutex);
        loop {
            let class_host_object = env.objc.get_host_object(receiver).unwrap();
            let &super::ClassHostObject { is_initialized, .. } =
                class_host_object.as_any().downcast_ref().unwrap();
            if is_initialized == InitializationStatus::Initialized {
                break;
            }
            pthread_cond_wait(env, cond, mutex);
        }
        pthread_mutex_unlock(env, mutex);

        let ThreadInitializer {
            ref mut waiters, ..
        } = *env.objc.initializer_threads.get_mut(&receiver).unwrap();
        *waiters -= 1;
        if *waiters == 0 {
            // We're the last waiter for this initialize, so clean up state on
            // the way out.
            pthread_cond_destroy(env, cond);
            pthread_mutex_destroy(env, mutex);
            env.objc.initializer_threads.remove(&receiver);
        }
    } else {
        log_dbg!(
            "Initializing {:?} on thread {}",
            env.objc.try_get_class_name(receiver),
            env.current_thread
        );
        let regs = env.cpu.save_arguments();

        let mutex = env.mem.alloc(stride_of::<pthread_mutex_t>()).cast();
        let cond = env.mem.alloc(stride_of::<pthread_cond_t>()).cast();
        pthread_mutex_init(env, mutex, ConstPtr::null());
        pthread_cond_init(env, cond, ConstPtr::null());
        env.objc.initializer_threads.insert(
            receiver,
            ThreadInitializer {
                mutex,
                cond,
                tid: env.current_thread,
                waiters: 0,
            },
        );

        let super::ClassHostObject { is_initialized, .. } = env.objc.borrow_mut(receiver);
        *is_initialized = InitializationStatus::Initializing;
        () = msg![env; receiver initialize];
        let super::ClassHostObject { is_initialized, .. } = env.objc.borrow_mut(receiver);
        *is_initialized = InitializationStatus::Initialized;
        env.cpu.restore_arguments(regs);
        log_dbg!(
            "Done initializing {:?} on thread {}",
            env.objc.try_get_class_name(receiver),
            env.current_thread
        );
        if env.objc.initializer_threads.get(&receiver).unwrap().waiters == 0 {
            // Nobody ended up waiting for this initializer, so we can just
            // destroy it.
            pthread_cond_destroy(env, cond);
            pthread_mutex_destroy(env, mutex);
            env.objc.initializer_threads.remove(&receiver);
        } else {
            pthread_mutex_lock(env, mutex);
            pthread_cond_broadcast(env, cond);
            pthread_mutex_unlock(env, mutex);
        }
    }
}

/// Find an object that can handle a message that an object doesn't understand.
fn find_other_receiver(env: &mut Environment, receiver: id, selector: SEL) -> id {
    let forwarding = env
        .objc
        .register_host_selector("forwardingTargetForSelector:".to_string(), &mut env.mem);
    let class = ObjC::read_isa(receiver, &env.mem);
    if selector != forwarding && env.objc.class_has_method(class, forwarding) {
        let target: id = msg_send(env, (receiver, forwarding, selector));
        if target != nil && target != receiver {
            return target;
        }
    }
    // Swift has its own strings and collections, which don't have all methods.
    let copy = crate::modern::foundation::host_copy(env, receiver);
    if copy == receiver {
        return nil;
    }
    let class = ObjC::read_isa(copy, &env.mem);
    if env.objc.class_has_method(class, selector) {
        copy
    } else {
        nil
    }
}

/// The class that a method comes from, unless that's only [NSObject].
fn has_own_method(env: &mut Environment, class: Class, name: &str) -> Option<SEL> {
    let selector = env
        .objc
        .register_host_selector(name.to_string(), &mut env.mem);
    let base = env.objc.get_known_class("NSObject", &mut env.mem);
    let base_metaclass = ObjC::read_isa(base, &env.mem);
    let mut class = class;
    while class != nil && class != base && class != base_metaclass {
        let Some(&super::ClassHostObject {
            superclass,
            ref methods,
            ..
        }) = env.objc.get_host_object(class)?.as_any().downcast_ref()
        else {
            return None;
        };
        if methods.contains_key(&selector) {
            return Some(selector);
        }
        class = superclass;
    }
    None
}

/// Let a class add a missing method. Returns whether it did.
fn resolve_method(env: &mut Environment, receiver: id, selector: SEL) -> bool {
    let class = ObjC::read_isa(receiver, &env.mem);
    if !env.objc.resolved_methods.insert((class, selector)) {
        return false;
    }
    let Some(&super::ClassHostObject { is_metaclass, .. }) = env
        .objc
        .get_host_object(class)
        .and_then(|object| object.as_any().downcast_ref())
    else {
        return false;
    };
    // Classes are asked about their own methods, too.
    let (asked, name, owner) = if is_metaclass {
        (receiver, "resolveClassMethod:", class)
    } else {
        let owner = ObjC::read_isa(class, &env.mem);
        (class, "resolveInstanceMethod:", owner)
    };
    let Some(resolve) = has_own_method(env, owner, name) else {
        return false;
    };
    let _: bool = msg_send(env, (asked, resolve, selector));
    env.objc.class_has_method(class, selector)
}

/// If a class has its own `forwardInvocation:`, get the function that makes an
/// invocation from the current arguments and calls that method.
fn forwarding_function(
    env: &mut Environment,
    class: Class,
    selector: SEL,
) -> Option<crate::abi::GuestFunction> {
    let forward = has_own_method(env, class, "forwardInvocation:")?;
    if forward == selector {
        return None;
    }
    env.guest_symbol("__ipain_forward")
}

/// The core implementation of `objc_msgSend`, the main function of Objective-C.
///
/// Note that while only two parameters (usually receiver and selector) are
/// defined by the wrappers over this function, a call to an `objc_msgSend`
/// variant may have additional arguments to be forwarded (or rather, left
/// untouched) by `objc_msgSend` when it tail-calls the method implementation it
/// looks up. This is invisible to the Rust type system; we're relying on
/// [crate::abi::CallFromGuest] here.
///
/// Similarly, the return value of `objc_msgSend` is whatever value is returned
/// by the method implementation. We are relying on CallFromGuest not
/// overwriting it.
#[allow(non_snake_case)]
fn objc_msgSend_inner(
    env: &mut Environment,
    receiver: id,
    selector: SEL,
    super2: Option<(Class, bool)>,
    tolerate_type_mismatch: bool,
    skip_initialize: bool,
) {
    log_dbg!(
        "Dispatching {} for {:?}",
        selector.as_str(&env.mem),
        receiver
    );
    let message_type_info = env.objc.message_type_info.take();
    let from_app = std::mem::take(&mut env.objc.message_from_app);

    if receiver == nil {
        // https://developer.apple.com/library/archive/documentation/Cocoa/Conceptual/ObjectiveC/Chapters/ocObjectsClasses.html#//apple_ref/doc/uid/TP30001163-CH11-SW7
        log_dbg!("[nil {}]", selector.as_str(&env.mem));
        env.cpu.clear_return_value();
        return;
    }

    let orig_class = match super2 {
        Some((class, _)) => class,
        None => ObjC::read_isa(receiver, &env.mem),
    };
    if orig_class == nil && is_64bit() {
        // Not an object, but there's no need to stop because of that.
        crate::modern::report_missing(format!(
            "object that was sent {}",
            selector.as_str(&env.mem)
        ));
        env.cpu.clear_return_value();
        return;
    }
    assert!(orig_class != nil);
    if !skip_initialize {
        maybe_initialize_class(env, receiver);
    }

    // Traverse the chain of superclasses to find the method implementation.

    let mut class = orig_class;
    loop {
        if class == nil {
            assert!(class != orig_class);

            if is_64bit() && super2.is_none() {
                let regs = env.cpu.save_arguments();
                let resolved = resolve_method(env, receiver, selector);
                let target = if resolved {
                    receiver
                } else {
                    find_other_receiver(env, receiver, selector)
                };
                env.cpu.restore_arguments(regs);
                if target != nil {
                    env.cpu.x_mut()[0] = guest_address(target.to_bits());
                    env.objc.message_from_app = from_app;
                    objc_msgSend_inner(env, target, selector, None, tolerate_type_mismatch, true);
                    return;
                }
            }

            if is_64bit() && super2.is_none() {
                if let Some(function) = forwarding_function(env, orig_class, selector) {
                    if from_app {
                        env.cpu.branch(function);
                    } else {
                        function.call_without_pushing_stack_frame(env);
                    }
                    return;
                }
            }

            let class_host_object = env.objc.get_host_object(orig_class).unwrap();
            let &super::ClassHostObject {
                ref name,
                is_metaclass,
                ..
            } = class_host_object.as_any().downcast_ref().unwrap();

            // On a real iPhone this throws an exception, which nearly always
            // means the app dies. If it's about a class we implement, it is
            // most likely our own fault for not implementing the method, so
            // do the next best thing: behave as if it was sent to nil.
            crate::modern::report_missing(format!(
                "method {}[{} {}]",
                if is_metaclass { "+" } else { "-" },
                name,
                selector.as_str(&env.mem),
            ));
            let _ = super2;
            env.cpu.clear_return_value();
            return;
        }

        let Some(host_object) = env.objc.get_host_object(class) else {
            assert!(is_64bit());
            // It isn't an object, or not one anymore.
            crate::modern::report_missing(format!(
                "object that was sent {}",
                selector.as_str(&env.mem)
            ));
            env.cpu.clear_return_value();
            return;
        };

        if let Some(&super::ClassHostObject {
            superclass,
            ref methods,
            ref guest_method_signatures,
            ref name,
            ..
        }) = host_object.as_any().downcast_ref()
        {
            // Skip method lookup on first iteration if this is the super-call
            // variant of objc_msgSend (look up the superclass first)
            if super2.is_some_and(|(_, skip)| skip) && class == orig_class {
                class = superclass;
                continue;
            }

            if let Some(imp) = methods.get(&selector) {
                log_dbg!("Found method on: {}", name);
                match imp {
                    IMP::Host(host_imp) => {
                        // TODO: do type checks when calling GuestIMPs too.
                        // That requires using Objective-C type strings,
                        // rather than Rust types, and should probably
                        // warn rather than panicking,
                        // because apps might rely on type punning.
                        if let Some((sent_type_id, sent_type_desc)) = message_type_info {
                            let (expected_type_id, expected_type_desc) = host_imp.type_info();
                            if sent_type_id != expected_type_id {
                                let msg = format!(
                                    "\
Type mismatch when sending message {} to {:?}!
- Message has type: {:?} / {}
- Method expects type: {:?} / {}",
                                    selector.as_str(&env.mem),
                                    receiver,
                                    sent_type_id,
                                    sent_type_desc,
                                    expected_type_id,
                                    expected_type_desc
                                );
                                // Apps do this all the time (e.g. a timer
                                // that calls a method without parameters),
                                // and it's harmless on a real iPhone.
                                let _ = tolerate_type_mismatch;
                                log_dbg!("Warning: {}", msg);
                                let _ = msg;
                            }
                        }
                        let host_imp = *host_imp;
                        if from_app {
                            let is_plain = name == "NSObject";
                            env.objc.note_host_method(orig_class, selector, is_plain);
                        }
                        host_imp.call_from_guest(env)
                    }
                    // We can't create a new stack frame, because that would
                    // interfere with pass-through of stack arguments.
                    IMP::Guest(guest_imp) => {
                        let guest_imp = *guest_imp;
                        if guest_imp.to_ptr().is_null() {
                            let name = name.clone();
                            crate::modern::report_missing(format!(
                                "method {} of {}, which has no code",
                                selector.as_str(&env.mem),
                                name,
                            ));
                            env.cpu.clear_return_value();
                            return;
                        }
                        if is_64bit() {
                            if let Some(&types) = guest_method_signatures.get(&selector) {
                                let types = env.mem.cstr_at(types);
                                crate::abi64::fix_float_arguments(&mut env.cpu, types);
                            }
                        }
                        if from_app && super2.is_none() {
                            let is_ready = match env
                                .objc
                                .get_host_object(receiver)
                                .and_then(|object| object.as_any().downcast_ref())
                            {
                                // `+initialize` could still have to be called.
                                Some(super::ClassHostObject {
                                    is_initialized,
                                    swift_initializer,
                                    ..
                                }) => {
                                    *is_initialized == InitializationStatus::Initialized
                                        && swift_initializer.is_none()
                                }
                                None => true,
                            };
                            if is_ready {
                                env.objc.method_cache.insert(
                                    orig_class.to_bits(),
                                    selector.to_ptr().to_bits(),
                                    guest_imp.addr_without_thumb_bit(),
                                );
                            }
                        }
                        if from_app {
                            // Continue there, as if the app had called it. This
                            // lets exceptions pass, and long chains of calls
                            // don't need much of the host's stack.
                            env.cpu.branch(guest_imp);
                        } else {
                            guest_imp.call_without_pushing_stack_frame(env)
                        }
                    }
                }
                return;
            } else {
                class = superclass;
            }
        } else if let Some(&super::UnimplementedClass {
            ref name,
            is_metaclass,
        }) = host_object.as_any().downcast_ref()
        {
            crate::modern::report_missing(format!(
                "class {} (wanted {}{})",
                name,
                if is_metaclass { "+" } else { "-" },
                selector.as_str(&env.mem),
            ));
            env.cpu.clear_return_value();
            return;
        } else if let Some(&super::FakeClass {
            ref name,
            is_metaclass,
        }) = host_object.as_any().downcast_ref()
        {
            log!(
                "Call to faked class \"{}\" ({:?}) {} method \"{}\". Behaving as if message was sent to nil.",
                name,
                class,
                if is_metaclass { "class" } else { "instance" },
                selector.as_str(&env.mem),
            );
            env.cpu.clear_return_value();
            return;
        } else {
            panic!(
                "Item {class:?} in superclass chain of object {receiver:?}'s class {orig_class:?} has an unexpected host object type."
            );
        }
    }
}

/// Standard variant of `objc_msgSend`. See [objc_msgSend_inner].
#[allow(non_snake_case)]
pub(crate) fn objc_msgSend(env: &mut Environment, receiver: id, selector: SEL) {
    objc_msgSend_inner(
        env, receiver, selector, /* super2: */ None, /* tolerate_type_mismatch: */ false,
        /* skip_initialize: */ false,
    )
}

#[allow(non_snake_case)]
pub(crate) fn _touchHLE_objc_msgSend_tolerant(env: &mut Environment, receiver: id, selector: SEL) {
    objc_msgSend_inner(
        env, receiver, selector, /* super2: */ None, /* tolerate_type_mismatch: */ true,
        /* skip_initialize: */ false,
    )
}

/// Variant of `objc_msgSend` that does not trigger `+initialize`.
#[allow(non_snake_case)]
pub(crate) fn _touchHLE_objc_msgSend_no_initialize(
    env: &mut Environment,
    receiver: id,
    selector: SEL,
) {
    objc_msgSend_inner(
        env, receiver, selector, /* super2: */ None, /* tolerate_type_mismatch: */ false,
        /* skip_initialize: */ true,
    )
}

/// Variant of `objc_msgSend` for methods that return a struct via a pointer.
/// See [objc_msgSend_inner].
///
/// The first parameter here is the pointer for the struct return. This is an
/// ABI detail that is usually hidden and handled behind-the-scenes by
/// [crate::abi], but `objc_msgSend` is a special case because of the
/// pass-through behaviour. Of course, the pass-through only works if the [IMP]
/// also has the pointer parameter. The caller therefore has to pick the
/// appropriate `objc_msgSend` variant depending on the method it wants to call.
pub(super) fn objc_msgSend_stret(
    env: &mut Environment,
    _stret: MutVoidPtr,
    receiver: id,
    selector: SEL,
) {
    objc_msgSend_inner(
        env, receiver, selector, /* super2: */ None, /* tolerate_type_mismatch: */ false,
        /* skip_initialize: */ false,
    )
}

#[allow(non_snake_case)]
pub(crate) fn _touchHLE_objc_msgSend_stret_tolerant(
    env: &mut Environment,
    _stret: MutVoidPtr,
    receiver: id,
    selector: SEL,
) {
    objc_msgSend_inner(
        env, receiver, selector, /* super2: */ None, /* tolerate_type_mismatch: */ true,
        /* skip_initialize: */ false,
    )
}

#[repr(C, packed)]
/// A pointer to this struct replaces the normal receiver parameter for
/// `objc_msgSendSuper2` and [msg_send_super2].
pub struct objc_super {
    pub receiver: id,
    /// If this is used with `objc_msgSendSuper`,
    /// this is a pointer to the superclass to look up the method on.
    /// If this is used with `objc_msgSendSuper2`, this is a pointer to a class
    /// and the superclass will be looked up from it.
    pub class: Class,
}
unsafe impl SafeRead for objc_super {}

/// Variant of `objc_msgSend` for supercalls. See [objc_msgSend_inner].
///
/// This variant has a weird ABI because it needs to receive an additional piece
/// of information (a class pointer), but it can't actually take this as an
/// extra parameter, because that would take one of the argument slots reserved
/// for arguments passed onto the method implementation. Hence the [objc_super]
/// pointer in place of the normal [id].
#[allow(non_snake_case)]
pub(super) fn objc_msgSendSuper2(
    env: &mut Environment,
    super_ptr: ConstPtr<objc_super>,
    selector: SEL,
) {
    let objc_super { receiver, class } = env.mem.read(super_ptr);

    // Rewrite first argument to match the normal ABI.
    if is_64bit() {
        env.cpu.x_mut()[0] = guest_address(receiver.to_bits());
    } else {
        crate::abi::write_next_arg(&mut 0, env.cpu.regs_mut(), &mut env.mem, receiver);
    }

    objc_msgSend_inner(
        env,
        receiver,
        selector,
        /* super2: */ Some((class, true)),
        /* tolerate_type_mismatch: */ false,
        /* skip_initialize: */ false,
    )
}

/// Older variant of [objc_msgSendSuper2]. The class is the superclass itself.
/// Compilers don't use it anymore, but apps that make classes at run-time do.
#[allow(non_snake_case)]
pub(super) fn objc_msgSendSuper(
    env: &mut Environment,
    super_ptr: ConstPtr<objc_super>,
    selector: SEL,
) {
    let objc_super { receiver, class } = env.mem.read(super_ptr);
    if is_64bit() {
        env.cpu.x_mut()[0] = guest_address(receiver.to_bits());
    } else {
        crate::abi::write_next_arg(&mut 0, env.cpu.regs_mut(), &mut env.mem, receiver);
    }
    objc_msgSend_inner(
        env,
        receiver,
        selector,
        /* super2: */ Some((class, false)),
        /* tolerate_type_mismatch: */ true,
        /* skip_initialize: */ false,
    )
}

// What apps call. Host code uses the functions above, because it needs them to
// return once the method has.
macro_rules! for_apps {
    ($($name:ident = $function:ident($($argument:ident: $type:ty),*);)*) => {
        $(#[allow(non_snake_case)]
        pub(super) fn $name(env: &mut Environment, $($argument: $type),*) {
            env.objc.message_from_app = is_64bit();
            $function(env, $($argument),*)
        })*
    };
}
for_apps! {
    app_msgSend = objc_msgSend(receiver: id, selector: SEL);
    app_msgSend_stret = objc_msgSend_stret(stret: MutVoidPtr, receiver: id, selector: SEL);
    app_msgSendSuper = objc_msgSendSuper(super_ptr: ConstPtr<objc_super>, selector: SEL);
    app_msgSendSuper2 = objc_msgSendSuper2(super_ptr: ConstPtr<objc_super>, selector: SEL);
}

/// Trait that assists with type-checking of [msg_send]'s arguments.
///
/// - Statically constrains the types of [msg_send]'s arguments so that the
///   first two are always [id] and [SEL].
/// - Provides the type ID to enable dynamic type checking of subsequent
///   arguments and the return type.
///
/// See `impl_HostIMP` for implementations. See also [MsgSendSuperSignature].
pub trait MsgSendSignature: 'static {
    /// Get the [TypeId] and a human-readable description for this signature.
    fn type_info() -> (TypeId, &'static str) {
        // Release builds need the name too, `encode_types` in runtime.rs turns
        // it into what apps get to see.
        let type_name = std::any::type_name::<Self>();
        (TypeId::of::<Self>(), type_name)
    }
}

/// Wrapper around [objc_msgSend] which, together with [msg], makes it easy to
/// send messages in host code. Warning: all types are inferred from the
/// call-site and they may not be checked, so be very sure you get them correct!
pub fn msg_send<R, P>(env: &mut Environment, args: P) -> R
where
    fn(&mut Environment, id, SEL): CallFromHost<R, P>,
    fn(&mut Environment, MutVoidPtr, id, SEL): CallFromHost<R, P>,
    (R, P): MsgSendSignature,
    R: GuestRet,
{
    // Provide type info for dynamic type checking.
    env.objc.message_type_info = Some(<(R, P) as MsgSendSignature>::type_info());
    if R::SIZE_IN_MEM.is_some() && !is_64bit() {
        (objc_msgSend_stret as fn(&mut Environment, MutVoidPtr, id, SEL)).call_from_host(env, args)
    } else {
        (objc_msgSend as fn(&mut Environment, id, SEL)).call_from_host(env, args)
    }
}

pub fn msg_send_no_type_checking<R, P>(env: &mut Environment, args: P) -> R
where
    fn(&mut Environment, id, SEL): CallFromHost<R, P>,
    fn(&mut Environment, MutVoidPtr, id, SEL): CallFromHost<R, P>,
    (R, P): MsgSendSignature,
    R: GuestRet,
{
    if R::SIZE_IN_MEM.is_some() && !is_64bit() {
        (_touchHLE_objc_msgSend_stret_tolerant as fn(&mut Environment, MutVoidPtr, id, SEL))
            .call_from_host(env, args)
    } else {
        (_touchHLE_objc_msgSend_tolerant as fn(&mut Environment, id, SEL)).call_from_host(env, args)
    }
}

/// Variant of [msg_send] which does not trigger `+initialize` on the receiver.
///
/// This is meant for sending `+load`: the Objective-C runtime guarantees that
/// `+load` runs before `+initialize`, so it must not go through the normal
/// [msg_send] path (which would call `maybe_initialize_class` first).
pub fn msg_send_no_initialize<R, P>(env: &mut Environment, args: P) -> R
where
    fn(&mut Environment, id, SEL): CallFromHost<R, P>,
    (R, P): MsgSendSignature,
    R: GuestRet,
{
    assert!(
        R::SIZE_IN_MEM.is_none(),
        "msg_send_no_initialize does not support struct returns"
    );
    // Provide type info for dynamic type checking.
    env.objc.message_type_info = Some(<(R, P) as MsgSendSignature>::type_info());
    (_touchHLE_objc_msgSend_no_initialize as fn(&mut Environment, id, SEL))
        .call_from_host(env, args)
}

/// Counterpart of [MsgSendSignature] for [msg_send_super2].
pub trait MsgSendSuperSignature: 'static {
    /// Signature with the [objc_super] pointer replaced by [id].
    type WithoutSuper: MsgSendSignature;
}

/// [msg_send] but for super-calls (calls [objc_msgSendSuper2]). You probably
/// want to use [msg_super] rather than calling this directly.
pub fn msg_send_super2<R, P>(env: &mut Environment, args: P) -> R
where
    fn(&mut Environment, ConstPtr<objc_super>, SEL): CallFromHost<R, P>,
    fn(&mut Environment, MutVoidPtr, ConstPtr<objc_super>, SEL): CallFromHost<R, P>,
    (R, P): MsgSendSuperSignature,
    R: GuestRet,
{
    // Provide type info for dynamic type checking.
    env.objc.message_type_info = Some(<(R, P) as MsgSendSuperSignature>::WithoutSuper::type_info());
    if R::SIZE_IN_MEM.is_some() && !is_64bit() {
        todo!() // no stret yet
    } else {
        (objc_msgSendSuper2 as fn(&mut Environment, ConstPtr<objc_super>, SEL))
            .call_from_host(env, args)
    }
}

/// Macro for sending a message which imitates the Objective-C messaging syntax.
/// See [msg_send] for the underlying implementation. Warning: all types are
/// inferred from the call-site and they may not be checked, so be very sure you
/// get them correct!
///
/// ```ignore
/// msg![env; foo setBar:bar withQux:qux];
/// ```
///
/// desugars to:
///
/// ```ignore
/// {
///     let sel = env.objc.lookup_selector("setFoo:withBar").unwrap();
///     msg_send(env, (foo, sel, bar, qux))
/// }
/// ```
///
/// Note that argument values that aren't a bare single identifier like `foo`
/// need to be bracketed.
///
/// See also [msg_class], if you want to send a message to a class.
#[macro_export]
macro_rules! msg {
    [$env:expr; $receiver:tt $name:ident $(: $arg1:tt $($($namen:ident)?: $argn:tt)*)?] => {
        {
            let sel = $crate::objc::selector!($($arg1;)? $name $($(, $($namen)?)*)?);
            let sel = $env.objc.lookup_selector(sel)
                .expect("Unknown selector");
            let args = ($receiver, sel, $($arg1, $($argn),*)?);
            $crate::objc::msg_send($env, args)
        }
    }
}
pub use crate::msg; // #[macro_export] is weird...

/// Variant of [msg] for super-calls.
///
/// Unlike the other variants, this macro can only be used within
/// [crate::objc::objc_classes], because it relies on that macro defining a
/// constant containing the name of the current class.
///
/// ```ignore
/// msg_super![env; this init]
/// ```
///
/// desugars to something like this, if the current class is `SomeClass`:
///
/// ```ignore
/// {
///     let super_arg_ptr = push_to_stack(env, objc_super {
///         receiver: this,
///         class: env.objc.get_known_class("SomeClass", &mut env.mem),
///     });
///     let sel = env.objc.lookup_selector("init").unwrap();
///     let res = msg_send_super2(env, (super_arg_ptr, sel));
///     pop_from_stack::<objc_super>(env);
///     res
/// }
/// ```
#[macro_export]
macro_rules! msg_super {
    [$env:expr; $receiver:tt $name:ident $(: $arg1:tt $($($namen:ident)?: $argn:tt)*)?] => {
        {
            let class = $env.objc.get_known_class(
                _OBJC_CURRENT_CLASS,
                &mut $env.mem
            );
            let sel = $crate::objc::selector!($($arg1;)? $name $($(, $($namen)?)*)?);
            let sel = $env.objc.lookup_selector(sel)
                .expect("Unknown selector");

            let sp = &mut $env.cpu.regs_mut()[$crate::cpu::Cpu::SP];
            let old_sp = *sp;
            *sp -= $crate::mem::stride_of::<$crate::objc::objc_super>();
            let super_ptr = $crate::mem::Ptr::from_bits(*sp);
            $env.mem.write(super_ptr, $crate::objc::objc_super {
                receiver: $receiver,
                class,
            });

            let args = (super_ptr.cast_const(), sel, $($arg1, $($argn),*)?);
            let res = $crate::objc::msg_send_super2($env, args);

            $env.cpu.regs_mut()[$crate::cpu::Cpu::SP] = old_sp;

            res
        }
    }
}
pub use crate::msg_super; // #[macro_export] is weird...

/// Variant of [msg] for sending a message to a named class. Useful for calling
/// class methods, especially `new`.
///
/// ```ignore
/// msg_class![env; SomeClass alloc]
/// ```
///
/// desugars to:
///
/// ```ignore
/// msg![env; (env.objc.get_known_class("SomeClass", &mut env.mem)) alloc]
/// ```
#[macro_export]
macro_rules! msg_class {
    [$env:expr; $receiver_class:ident $name:ident $(: $arg1:tt $($($namen:ident)?: $argn:tt)*)?] => {
        {
            let class = $env.objc.get_known_class(
                stringify!($receiver_class),
                &mut $env.mem
            );
            $crate::objc::msg![$env; class $name $(: $arg1 $($($namen)?: $argn)*)?]
        }
    }
}
pub use crate::msg_class; // #[macro_export] is weird...

/// Shorthand for `let _: id = msg![env; object retain];`
pub fn retain(env: &mut Environment, object: id) -> id {
    if object == nil {
        // fast path
        return nil;
    }
    msg![env; object retain]
}

/// Shorthand for `() = msg![env; object release];`
pub fn release(env: &mut Environment, object: id) {
    if object == nil {
        // fast path
        return;
    }
    msg![env; object release]
}

/// Shorthand for `let _: id = msg![env; object autorelease];`
pub fn autorelease(env: &mut Environment, object: id) -> id {
    if object == nil {
        // fast path
        return nil;
    }
    msg![env; object autorelease]
}
