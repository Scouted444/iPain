/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! UIKit additions: layout, view controller containment, block-based
//! animations and so on.

use crate::abi::CallFromHost;
use crate::frameworks::core_animation::ca_transaction;
use crate::frameworks::core_graphics::{CGFloat, CGPoint, CGRect, CGSize};
use crate::frameworks::foundation::{ns_string, NSInteger, NSTimeInterval, NSUInteger};
use crate::frameworks::uikit::ui_view::{self, ui_control};
use crate::libc::dispatch;
use crate::objc::blocks::{call_block, invoke_fn, _Block_copy, _Block_release};
use crate::objc::{
    autorelease, id, msg, msg_class, nil, objc_classes, release, retain, Class, ClassExports,
    HostObject,
};
use crate::Environment;
use std::collections::HashMap;
use std::time::Duration;

#[derive(Default)]
pub struct State {
    /// Whether any view might need layout. Lets us skip looking at the view
    /// tree most of the time.
    layout_dirty: bool,
    views: HashMap<id, ViewState>,
    controllers: HashMap<id, ControllerState>,
    /// Root view controllers of windows (strong references).
    root_controllers: HashMap<id, id>,
    /// `windowLevel` of windows, if it isn't 0.
    window_levels: HashMap<id, CGFloat>,
    pub(super) main_operation_queue: Option<id>,
}

/// Extra state for a `UIView`, created on demand.
struct ViewState {
    needs_layout: bool,
    /// Opposite of `translatesAutoresizingMaskIntoConstraints`
    uses_auto_layout: bool,
    /// Auto Layout: horizontal and vertical content hugging, then compression
    /// resistance
    priorities: [f32; 4],
    autoresizing_mask: NSUInteger,
    autoresizes_subviews: bool,
    content_mode: NSInteger,
    /// `UIColor*`, strong reference
    tint_color: id,
}
impl Default for ViewState {
    fn default() -> Self {
        ViewState {
            needs_layout: true,
            uses_auto_layout: false,
            priorities: [250.0, 250.0, 750.0, 750.0],
            autoresizing_mask: 0,
            autoresizes_subviews: true,
            content_mode: 0,
            tint_color: nil,
        }
    }
}

/// Extra state for a `UIViewController`, created on demand.
#[derive(Default)]
struct ControllerState {
    title: id,
    /// Weak reference
    parent: id,
    /// Strong references
    children: Vec<id>,
    /// Strong reference
    presented: id,
    /// Weak reference
    presenting: id,
    /// Between `viewWillAppear:` and `viewDidDisappear:`
    visible: bool,
    /// What [beginAppearanceTransition:animated:] was called with
    transition: Option<(bool, bool)>,
}

fn view_state(env: &mut Environment, view: id) -> &mut ViewState {
    env.framework_state
        .modern
        .view
        .views
        .entry(view)
        .or_default()
}
fn controller_state(env: &mut Environment, controller: id) -> &mut ControllerState {
    env.framework_state
        .modern
        .view
        .controllers
        .entry(controller)
        .or_default()
}

pub fn object_will_dealloc(env: &mut Environment, object: id) {
    let state = &mut env.framework_state.modern.view;
    if let Some(ViewState { tint_color, .. }) = state.views.remove(&object) {
        release(env, tint_color);
    }
    let state = &mut env.framework_state.modern.view;
    state.window_levels.remove(&object);
    if let Some(controller) = state.root_controllers.remove(&object) {
        release(env, controller);
    }
    let state = &mut env.framework_state.modern.view;
    if let Some(controller) = state.controllers.remove(&object) {
        let ControllerState {
            title,
            children,
            presented,
            ..
        } = controller;
        for &child in children.iter().chain([&presented]) {
            if let Some(child) = env.framework_state.modern.view.controllers.get_mut(&child) {
                if child.parent == object {
                    child.parent = nil;
                }
                if child.presenting == object {
                    child.presenting = nil;
                }
            }
        }
        release(env, title);
        release(env, presented);
        for child in children {
            release(env, child);
        }
    }
}

// === Layout ===

pub fn set_needs_layout(env: &mut Environment, view: id) {
    view_state(env, view).needs_layout = true;
    env.framework_state.modern.view.layout_dirty = true;
}

pub fn set_layout_dirty(env: &mut Environment) {
    env.framework_state.modern.view.layout_dirty = true;
}
pub fn layout_priorities(env: &mut Environment, view: id) -> &mut [f32; 4] {
    &mut view_state(env, view).priorities
}

/// Called by `UIView` after its size might have changed.
pub fn view_resized(env: &mut Environment, view: id, old: CGSize, new: CGSize) {
    if old == new {
        return;
    }
    set_needs_layout(env, view);
    if view_state(env, view).autoresizes_subviews {
        for subview in ui_view::subviews_of(env, view) {
            autoresize(env, subview, old, new);
        }
    }
}

const UIVIEW_AUTORESIZING_FLEXIBLE_LEFT_MARGIN: NSUInteger = 1 << 0;
const UIVIEW_AUTORESIZING_FLEXIBLE_WIDTH: NSUInteger = 1 << 1;
const UIVIEW_AUTORESIZING_FLEXIBLE_RIGHT_MARGIN: NSUInteger = 1 << 2;
const UIVIEW_AUTORESIZING_FLEXIBLE_TOP_MARGIN: NSUInteger = 1 << 3;
const UIVIEW_AUTORESIZING_FLEXIBLE_HEIGHT: NSUInteger = 1 << 4;
const UIVIEW_AUTORESIZING_FLEXIBLE_BOTTOM_MARGIN: NSUInteger = 1 << 5;

/// Apply autoresizing on one axis: distribute the difference between the
/// flexible parts, in proportion to their size.
fn autoresize_axis(
    (origin, size): (CGFloat, CGFloat),
    old: CGFloat,
    new: CGFloat,
    (flexible_before, flexible_size, flexible_after): (bool, bool, bool),
) -> (CGFloat, CGFloat) {
    let before = origin;
    let after = old - (origin + size);
    let flexible_count = [flexible_before, flexible_size, flexible_after]
        .into_iter()
        .filter(|&flexible| flexible)
        .count() as CGFloat;
    if flexible_count == 0.0 {
        return (origin, size);
    }
    let delta = new - old;
    let mut total = 0.0;
    for (flexible, value) in [
        (flexible_before, before),
        (flexible_size, size),
        (flexible_after, after),
    ] {
        if flexible {
            total += value.max(0.0);
        }
    }
    let share = |flexible: bool, value: CGFloat| {
        if !flexible {
            0.0
        } else if total > 0.0 {
            delta * value.max(0.0) / total
        } else {
            delta / flexible_count
        }
    };
    (
        origin + share(flexible_before, before),
        (size + share(flexible_size, size)).max(0.0),
    )
}

fn autoresize(env: &mut Environment, view: id, old: CGSize, new: CGSize) {
    let mask = view_state(env, view).autoresizing_mask;
    if mask == 0 {
        return;
    }
    let frame: CGRect = msg![env; view frame];
    let (x, width) = autoresize_axis(
        (frame.origin.x, frame.size.width),
        old.width,
        new.width,
        (
            mask & UIVIEW_AUTORESIZING_FLEXIBLE_LEFT_MARGIN != 0,
            mask & UIVIEW_AUTORESIZING_FLEXIBLE_WIDTH != 0,
            mask & UIVIEW_AUTORESIZING_FLEXIBLE_RIGHT_MARGIN != 0,
        ),
    );
    let (y, height) = autoresize_axis(
        (frame.origin.y, frame.size.height),
        old.height,
        new.height,
        (
            mask & UIVIEW_AUTORESIZING_FLEXIBLE_TOP_MARGIN != 0,
            mask & UIVIEW_AUTORESIZING_FLEXIBLE_HEIGHT != 0,
            mask & UIVIEW_AUTORESIZING_FLEXIBLE_BOTTOM_MARGIN != 0,
        ),
    );
    () = msg![env; view setFrame:(CGRect {
        origin: CGPoint { x, y },
        size: CGSize { width, height },
    })];
}

/// Lay out a single view, if it needs it or `force` is set.
pub fn layout_view(env: &mut Environment, view: id, force: bool) {
    let needs_layout = std::mem::replace(&mut view_state(env, view).needs_layout, false);
    if !needs_layout && !force {
        return;
    }
    let controller = ui_view::controller_of(env, view);
    if controller != nil {
        () = msg![env; controller viewWillLayoutSubviews];
    }
    () = msg![env; view layoutSubviews];
    super::support::did_layout(env, view);
    // Adding a subview requests layout, but that's what just happened.
    view_state(env, view).needs_layout = false;
    if controller != nil {
        () = msg![env; controller viewDidLayoutSubviews];
    }
}

fn layout_tree(env: &mut Environment, view: id) {
    layout_view(env, view, /* force: */ false);
    for subview in ui_view::subviews_of(env, view) {
        // An earlier sibling's layout might have removed it.
        if ui_view::superview_of(env, subview) == Some(view) {
            layout_tree(env, subview);
        }
    }
}

/// Called by the main run loop before anything is drawn.
pub fn layout_windows(env: &mut Environment) {
    // Layout can dirty other views, but don't let that go on forever.
    for _ in 0..8 {
        if !std::mem::take(&mut env.framework_state.modern.view.layout_dirty) {
            return;
        }
        for window in env.framework_state.uikit.ui_view.ui_window.windows.clone() {
            if !msg![env; window isHidden] {
                super::support::solve_layout(env, window);
                layout_tree(env, window);
            }
        }
    }
}

/// Called by `UIView` once a subview has been added to it.
pub fn subview_added(env: &mut Environment, superview: id, view: id) {
    set_needs_layout(env, superview);
    set_needs_layout(env, view);

    () = msg![env; view didMoveToSuperview];
    () = msg![env; superview didAddSubview:view];

    let window: id = msg![env; view window];
    if window != nil {
        fn did_move_to_window(env: &mut Environment, view: id) {
            () = msg![env; view didMoveToWindow];
            for subview in ui_view::subviews_of(env, view) {
                did_move_to_window(env, subview);
            }
        }
        let appeared = child_controllers_in(env, view, /* visible: */ false);
        for &controller in &appeared {
            () = msg![env; controller viewWillAppear:false];
            controller_state(env, controller).visible = true;
        }
        did_move_to_window(env, view);
        for controller in appeared {
            () = msg![env; controller viewDidAppear:false];
        }
    }
}

/// Called by `UIView` for removing a view from its superview. Everything that
/// has to happen before and after the removal is done here.
pub fn remove_subview(env: &mut Environment, view: id, remove: impl FnOnce(&mut Environment)) {
    let window: id = msg![env; view window];
    if window == nil || !crate::abi64::is_64bit() {
        return remove(env);
    }
    retain(env, view);
    let disappeared = child_controllers_in(env, view, /* visible: */ true);
    for &controller in &disappeared {
        retain(env, controller);
        () = msg![env; controller viewWillDisappear:false];
    }
    remove(env);
    fn left_window(env: &mut Environment, view: id) {
        () = msg![env; view didMoveToWindow];
        for subview in ui_view::subviews_of(env, view) {
            left_window(env, subview);
        }
    }
    let window: id = msg![env; view window];
    if window == nil {
        left_window(env, view);
    }
    () = msg![env; view didMoveToSuperview];
    for controller in disappeared {
        () = msg![env; controller viewDidDisappear:false];
        controller_state(env, controller).visible = false;
        release(env, controller);
    }
    release(env, view);
}

/// Find the view controllers in a part of the view hierarchy that have to be
/// told that they (dis)appear. For those that aren't in a container, and for
/// those in the containers that are part of iOS, something else does this.
fn child_controllers_in(env: &mut Environment, view: id, visible: bool) -> Vec<id> {
    let mut res = Vec::new();
    let mut views = vec![view];
    while let Some(view) = views.pop() {
        views.extend(ui_view::subviews_of(env, view));
        let controller = ui_view::view_controller_of(env, view);
        if controller == nil {
            continue;
        }
        let &mut ControllerState {
            parent,
            visible: is_visible,
            ..
        } = controller_state(env, controller);
        if parent == nil || is_visible != visible {
            continue;
        }
        let sel = env
            .objc
            .register_host_selector("_ip_managesAppearance".to_string(), &mut env.mem);
        if msg![env; parent respondsToSelector:sel]
            || !msg![env; parent shouldAutomaticallyForwardAppearanceMethods]
        {
            continue;
        }
        res.push(controller);
    }
    res
}

/// Called by `UIViewController`'s own `viewWillAppear:` etc.
pub fn controller_visibility_changed(env: &mut Environment, controller: id, visible: bool) {
    controller_state(env, controller).visible = visible;
}

// === View controllers ===

/// Add the root view controller's view to a window, if that hasn't happened
/// yet. UIKit puts this off until the window becomes visible.
fn window_level(env: &Environment, window: id) -> CGFloat {
    let levels = &env.framework_state.modern.view.window_levels;
    levels.get(&window).copied().unwrap_or(0.0)
}
/// Put a window in front of all others, except for those with a higher level.
pub fn bring_window_to_front(env: &mut Environment, window: id) {
    let level = window_level(env, window);
    let mut windows =
        std::mem::take(&mut env.framework_state.uikit.ui_view.ui_window.windows);
    if let Some(index) = windows.iter().position(|&other| other == window) {
        windows.remove(index);
        let index = windows
            .iter()
            .position(|&other| window_level(env, other) > level)
            .unwrap_or(windows.len());
        windows.insert(index, window);
    }
    env.framework_state.uikit.ui_view.ui_window.windows = windows;
}

pub fn attach_root_controller(env: &mut Environment, window: id) {
    let Some(&controller) = env
        .framework_state
        .modern
        .view
        .root_controllers
        .get(&window)
    else {
        return;
    };
    let view: id = msg![env; controller view];
    if ui_view::superview_of(env, view) == Some(window) {
        return;
    }
    let frame: CGRect = if super::is_ios7_app(env) {
        msg![env; window bounds]
    } else {
        let screen: id = msg_class![env; UIScreen mainScreen];
        msg![env; screen applicationFrame]
    };
    () = msg![env; view setFrame:frame];
    () = msg![env; window addSubview:view];
}

fn window_of_controller(env: &mut Environment, controller: id) -> id {
    let view: id = msg![env; controller view];
    let window: id = msg![env; view window];
    if window != nil {
        return window;
    }
    let application: id = msg_class![env; UIApplication sharedApplication];
    msg![env; application keyWindow]
}

fn present(env: &mut Environment, presenting: id, presented: id, animated: bool, completion: id) {
    if presented == nil || controller_state(env, presenting).presented != nil {
        log!("Warning: ignoring attempt to present {presented:?} on {presenting:?}");
        return;
    }
    let window = window_of_controller(env, presenting);
    retain(env, presented);
    controller_state(env, presenting).presented = presented;
    controller_state(env, presented).presenting = presenting;

    let view: id = msg![env; presented view];
    let bounds: CGRect = msg![env; window bounds];
    () = msg![env; view setFrame:bounds];
    // UIWindow sends view{Will,Did}Appear:
    () = msg![env; window addSubview:view];
    if animated {
        slide(env, view, bounds.size.height, 0.0, nil);
    }
    if completion != nil {
        let delay = if animated { 0.35 } else { 0.0 };
        dispatch::after_delay(env, Duration::from_secs_f64(delay), completion);
    }
}

/// Move a view vertically, like when presenting a view controller.
fn slide(env: &mut Environment, view: id, from: CGFloat, to: CGFloat, _unused: id) {
    let frame: CGRect = msg![env; view frame];
    let at = |y| CGRect {
        origin: CGPoint { x: frame.origin.x, y },
        size: frame.size,
    };
    let (from, to) = (at(from), at(to));
    () = msg![env; view setFrame:from];
    () = msg_class![env; UIView beginAnimations:nil context:(crate::mem::ConstVoidPtr::null())];
    () = msg_class![env; UIView setAnimationDuration:(0.35 as NSTimeInterval)];
    () = msg![env; view setFrame:to];
    () = msg_class![env; UIView commitAnimations];
}

fn dismiss(env: &mut Environment, controller: id, completion: id) {
    // This can be sent to either side.
    let presenting = if controller_state(env, controller).presented != nil {
        controller
    } else {
        let mut controller = controller;
        loop {
            let &mut ControllerState {
                parent, presenting, ..
            } = controller_state(env, controller);
            if presenting != nil {
                break presenting;
            }
            if parent == nil {
                return call_later(env, completion);
            }
            controller = parent;
        }
    };
    let presented = std::mem::replace(&mut controller_state(env, presenting).presented, nil);
    if presented == nil {
        return call_later(env, completion);
    }
    // Dismiss anything that's on top of it, too.
    if controller_state(env, presented).presented != nil {
        dismiss(env, presented, nil);
    }
    controller_state(env, presented).presenting = nil;
    let view: id = msg![env; presented view];
    () = msg![env; presented viewWillDisappear:false];
    () = msg![env; view removeFromSuperview];
    () = msg![env; presented viewDidDisappear:false];
    call_later(env, completion);
    autorelease(env, presented);
}

fn call_later(env: &mut Environment, block: id) {
    if block != nil {
        dispatch::after_delay(env, Duration::ZERO, block);
    }
}

// === Animations ===

const UIVIEW_ANIMATION_OPTION_REPEAT: NSUInteger = 1 << 3;
const UIVIEW_ANIMATION_OPTION_AUTOREVERSE: NSUInteger = 1 << 4;

fn animate(
    env: &mut Environment,
    duration: NSTimeInterval,
    delay: NSTimeInterval,
    options: NSUInteger,
    animations: id,
    completion: id,
) {
    let count = if duration <= 0.0 {
        call_block(env, animations);
        0
    } else {
        () = msg_class![env; UIView beginAnimations:nil context:(crate::mem::ConstVoidPtr::null())];
        () = msg_class![env; UIView setAnimationDuration:duration];
        if delay > 0.0 {
            () = msg_class![env; UIView setAnimationDelay:delay];
        }
        let curve = ((options >> 16) & 3) as NSInteger;
        () = msg_class![env; UIView setAnimationCurve:curve];
        if options & UIVIEW_ANIMATION_OPTION_REPEAT != 0 {
            () = msg_class![env; UIView setAnimationRepeatCount:(f32::MAX)];
        }
        if options & UIVIEW_ANIMATION_OPTION_AUTOREVERSE != 0 {
            () = msg_class![env; UIView setAnimationRepeatAutoreverses:true];
        }
        call_block(env, animations);
        let count = ca_transaction::ThreadLocalState::get_current_transaction(env)
            .map_or(0, |transaction| transaction.get_animations().len());
        () = msg_class![env; UIView commitAnimations];
        count
    };
    if completion == nil || (options & UIVIEW_ANIMATION_OPTION_REPEAT != 0 && count != 0) {
        return;
    }
    // If nothing ended up being animated, UIKit doesn't wait.
    let delay = if count == 0 { 0.0 } else { duration + delay };
    let helper: id = msg_class![env; _ipain_AnimationCompletion new];
    let block = _Block_copy(env, completion);
    env.objc
        .borrow_mut::<AnimationCompletionHostObject>(helper)
        .block = block;
    let sel = env.objc.lookup_selector("_ipain_finish").unwrap();
    () = msg![env; helper performSelector:sel withObject:nil afterDelay:delay];
    release(env, helper);
}

struct AnimationCompletionHostObject {
    block: id,
}
impl HostObject for AnimationCompletionHostObject {}

#[derive(Default)]
struct AttributedStringHostObject {
    string: id,
    attributes: id,
}
impl HostObject for AttributedStringHostObject {}

pub const CLASSES: ClassExports = objc_classes! {

(env, this, _cmd);

@implementation _ipain_AnimationCompletion: NSObject

+ (id)allocWithZone:(crate::objc::NSZonePtr)_zone {
    let host_object = Box::new(AnimationCompletionHostObject { block: nil });
    env.objc.alloc_object(this, host_object, &mut env.mem)
}
- (())_ipain_finish {
    let block = env.objc.borrow::<AnimationCompletionHostObject>(this).block;
    () = invoke_fn(env, block).call_from_host(env, (block, true));
}
- (())dealloc {
    let block = env.objc.borrow::<AnimationCompletionHostObject>(this).block;
    _Block_release(env, block);
    env.objc.dealloc_object(this, &mut env.mem)
}

@end

// TODO: only supports a single set of attributes for the whole string
@implementation NSAttributedString: NSObject

+ (id)allocWithZone:(crate::objc::NSZonePtr)_zone {
    let host_object = Box::<AttributedStringHostObject>::default();
    env.objc.alloc_object(this, host_object, &mut env.mem)
}
- (id)initWithString:(id)string {
    msg![env; this initWithString:string attributes:nil]
}
- (id)initWithString:(id)string attributes:(id)attributes {
    let string: id = msg![env; string copy];
    let attributes: id = msg![env; attributes copy];
    *env.objc.borrow_mut(this) = AttributedStringHostObject { string, attributes };
    this
}
- (())dealloc {
    let &AttributedStringHostObject { string, attributes } = env.objc.borrow(this);
    release(env, string);
    release(env, attributes);
    env.objc.dealloc_object(this, &mut env.mem)
}
- (id)copyWithZone:(crate::objc::NSZonePtr)_zone {
    retain(env, this)
}
- (id)string {
    env.objc.borrow::<AttributedStringHostObject>(this).string
}
- (NSUInteger)length {
    let string = env.objc.borrow::<AttributedStringHostObject>(this).string;
    msg![env; string length]
}
- (id)_ipain_attributes {
    env.objc.borrow::<AttributedStringHostObject>(this).attributes
}

@end

@implementation NSMutableAttributedString: NSAttributedString
@end

};

pub const EXTENSIONS: ClassExports = objc_classes! {

(env, this, _cmd);

@implementation UIView: UIResponder

+ (())animateWithDuration:(NSTimeInterval)duration animations:(id)animations {
    animate(env, duration, 0.0, 0, animations, nil)
}
+ (())animateWithDuration:(NSTimeInterval)duration
               animations:(id)animations
               completion:(id)completion {
    animate(env, duration, 0.0, 0, animations, completion)
}
+ (())animateWithDuration:(NSTimeInterval)duration
                    delay:(NSTimeInterval)delay
                  options:(NSUInteger)options
               animations:(id)animations
               completion:(id)completion {
    animate(env, duration, delay, options, animations, completion)
}
// TODO: actual spring animation
+ (())animateWithDuration:(NSTimeInterval)duration
                    delay:(NSTimeInterval)delay
   usingSpringWithDamping:(CGFloat)_damping
    initialSpringVelocity:(CGFloat)_velocity
                  options:(NSUInteger)options
               animations:(id)animations
               completion:(id)completion {
    // Ease out looks closest
    animate(env, duration, delay, options | (2 << 16), animations, completion)
}
+ (())transitionWithView:(id)_view
                duration:(NSTimeInterval)duration
                 options:(NSUInteger)options
              animations:(id)animations
              completion:(id)completion {
    animate(env, duration, 0.0, options & 0xffff, animations, completion)
}
+ (())performWithoutAnimation:(id)block {
    call_block(env, block)
}
+ (())setAnimationsEnabled:(bool)_enabled {}
+ (bool)areAnimationsEnabled { true }
+ (bool)requiresConstraintBasedLayout { false }

- (())setNeedsLayout {
    set_needs_layout(env, this)
}
- (())layoutIfNeeded {
    let mut root = this;
    while let Some(superview) = ui_view::superview_of(env, root) {
        if superview == nil {
            break;
        }
        root = superview;
    }
    // Setting one view's frame can change what another one's should be.
    for _ in 0..3 {
        env.framework_state.modern.view.layout_dirty = false;
        super::support::solve_layout(env, root);
        layout_tree(env, this);
        if !env.framework_state.modern.view.layout_dirty {
            break;
        }
    }
    // There might be something to do elsewhere.
    env.framework_state.modern.view.layout_dirty = true;
}
- (())didMoveToSuperview {}
- (())didMoveToWindow {}
- (())willMoveToSuperview:(id)_superview {}
- (())willMoveToWindow:(id)_window {}
- (())didAddSubview:(id)_view {}
- (())willRemoveSubview:(id)_view {}
- (())updateConstraints {}
- (())setNeedsUpdateConstraints {}
- (bool)translatesAutoresizingMaskIntoConstraints {
    !view_state(env, this).uses_auto_layout
}
- (())setTranslatesAutoresizingMaskIntoConstraints:(bool)translates {
    view_state(env, this).uses_auto_layout = !translates;
    set_layout_dirty(env);
}

- (())setAutoresizingMask:(NSUInteger)mask {
    view_state(env, this).autoresizing_mask = mask;
}
- (NSUInteger)autoresizingMask {
    view_state(env, this).autoresizing_mask
}
- (())setAutoresizesSubviews:(bool)enabled {
    view_state(env, this).autoresizes_subviews = enabled;
}
- (bool)autoresizesSubviews {
    view_state(env, this).autoresizes_subviews
}
- (())setContentMode:(NSInteger)mode {
    view_state(env, this).content_mode = mode;
}
- (NSInteger)contentMode {
    view_state(env, this).content_mode
}

- (())setTintColor:(id)color {
    retain(env, color);
    let old = std::mem::replace(&mut view_state(env, this).tint_color, color);
    release(env, old);
    () = msg![env; this tintColorDidChange];
}
- (id)tintColor {
    let mut view = this;
    while view != nil {
        let tint_color = view_state(env, view).tint_color;
        if tint_color != nil {
            return tint_color;
        }
        view = ui_view::superview_of(env, view).unwrap_or(nil);
    }
    let (r, g, b, a): (CGFloat, CGFloat, CGFloat, CGFloat) = (0.0, 0.478, 1.0, 1.0);
    msg_class![env; UIColor colorWithRed:r green:g blue:b alpha:a]
}
- (())tintColorDidChange {}

- (())insertSubview:(id)view aboveSubview:(id)sibling {
    let subviews = ui_view::subviews_of(env, this);
    let sibling_idx = subviews.iter().position(|&other| other == sibling);
    let view_idx = subviews.iter().position(|&other| other == view);
    let Some(mut idx) = sibling_idx else {
        return msg![env; this addSubview:view];
    };
    if view_idx.is_none_or(|view_idx| view_idx > idx) {
        idx += 1;
    }
    msg![env; this insertSubview:view atIndex:(idx as NSInteger)]
}
- (())exchangeSubviewAtIndex:(NSInteger)a withSubviewAtIndex:(NSInteger)b {
    let (a, b) = (a.min(b), a.max(b));
    let subviews = ui_view::subviews_of(env, this);
    let (view_a, view_b) = (subviews[a as usize], subviews[b as usize]);
    if a != b {
        () = msg![env; this insertSubview:view_b atIndex:a];
        () = msg![env; this insertSubview:view_a atIndex:b];
    }
}
- (bool)isDescendantOfView:(id)other {
    let mut view = this;
    while view != nil {
        if view == other {
            return true;
        }
        view = ui_view::superview_of(env, view).unwrap_or(nil);
    }
    false
}
- (id)viewWithTag:(NSInteger)tag {
    let this_tag: NSInteger = msg![env; this tag];
    if this_tag == tag {
        return this;
    }
    for subview in ui_view::subviews_of(env, this) {
        let found: id = msg![env; subview viewWithTag:tag];
        if found != nil {
            return found;
        }
    }
    nil
}

- (CGSize)intrinsicContentSize {
    CGSize { width: -1.0, height: -1.0 }
}
- (())sizeToFit {
    let CGRect { origin, size: old_size } = msg![env; this frame];
    let size: CGSize = msg![env; this sizeThatFits:old_size];
    msg![env; this setFrame:(CGRect { origin, size })]
}
- (())setIsAccessibilityElement:(bool)_is {}

@end

@implementation UIResponder: NSObject

- (())touchesCancelled:(id)touches withEvent:(id)event {
    let next: id = msg![env; this nextResponder];
    if next != nil {
        () = msg![env; next touchesCancelled:touches withEvent:event];
    }
}
- (bool)canBecomeFirstResponder { false }
- (bool)canResignFirstResponder { true }

@end

@implementation UIControl: UIView

- (())sendActionsForControlEvents:(NSUInteger)events {
    for bit in 0..32 {
        if events & (1 << bit) != 0 {
            ui_control::send_actions(env, this, nil, 1 << bit);
        }
    }
}

@end

@implementation UILabel: UIView

- (())setAdjustsFontSizeToFitWidth:(bool)_adjusts {
    // TODO
}
- (())setMinimumScaleFactor:(CGFloat)_factor {}
- (())setAttributedText:(id)text {
    let attributes: id = msg![env; text _ipain_attributes];
    if attributes != nil {
        let key = ns_string::get_static_str(env, "NSFont");
        let font: id = msg![env; attributes objectForKey:key];
        if font != nil {
            () = msg![env; this setFont:font];
        }
        let key = ns_string::get_static_str(env, "NSColor");
        let color: id = msg![env; attributes objectForKey:key];
        if color != nil {
            () = msg![env; this setTextColor:color];
        }
    }
    let string: id = msg![env; text string];
    msg![env; this setText:string]
}
- (CGSize)sizeThatFits:(CGSize)size {
    let text: id = msg![env; this text];
    let font: id = msg![env; this font];
    let lines: NSInteger = msg![env; this numberOfLines];
    if text == nil {
        return CGSize { width: 0.0, height: 0.0 };
    }
    let CGSize { width, height } = if lines == 1 || size.width <= 0.0 {
        msg![env; text sizeWithFont:font]
    } else {
        let max = CGSize { width: size.width, height: CGFloat::MAX };
        msg![env; text sizeWithFont:font constrainedToSize:max]
    };
    CGSize { width: width.ceil(), height: height.ceil() }
}
- (CGSize)intrinsicContentSize {
    msg![env; this sizeThatFits:(CGSize { width: 0.0, height: 0.0 })]
}

@end

@implementation UIButton: UIControl

- (CGSize)sizeThatFits:(CGSize)size {
    let label: id = msg![env; this titleLabel];
    let CGSize { width, height } = msg![env; label sizeThatFits:size];
    let image_view: id = msg![env; this imageView];
    let image: id = msg![env; image_view image];
    let image: CGSize = if image == nil {
        CGSize { width: 0.0, height: 0.0 }
    } else {
        msg![env; image size]
    };
    if width == 0.0 && image.width > 0.0 {
        return image;
    }
    CGSize {
        width: (width + image.width).max(30.0),
        height: (height + 12.0).max(image.height),
    }
}
- (CGSize)intrinsicContentSize {
    msg![env; this sizeThatFits:(CGSize { width: 0.0, height: 0.0 })]
}

@end

@implementation UIImageView: UIView

- (CGSize)sizeThatFits:(CGSize)_size {
    let image: id = msg![env; this image];
    if image == nil {
        CGSize { width: 0.0, height: 0.0 }
    } else {
        msg![env; image size]
    }
}
- (CGSize)intrinsicContentSize {
    let image: id = msg![env; this image];
    if image == nil {
        CGSize { width: -1.0, height: -1.0 }
    } else {
        msg![env; image size]
    }
}

@end

@implementation UIWindow: UIView

- (id)rootViewController {
    env.framework_state.modern.view.root_controllers.get(&this).copied().unwrap_or(nil)
}
- (())setRootViewController:(id)controller {
    retain(env, controller);
    let roots = &mut env.framework_state.modern.view.root_controllers;
    let old = if controller == nil {
        roots.remove(&this)
    } else {
        roots.insert(this, controller)
    };
    if let Some(old) = old {
        if old != controller {
            let view: id = msg![env; old view];
            if ui_view::superview_of(env, view) == Some(this) {
                () = msg![env; view removeFromSuperview];
            }
        }
        release(env, old);
    }
    if controller != nil && !msg![env; this isHidden] {
        attach_root_controller(env, this);
    }
}
- (())setWindowLevel:(CGFloat)level {
    if level == window_level(env, this) {
        return;
    }
    env.framework_state.modern.view.window_levels.insert(this, level);
    bring_window_to_front(env, this);
}
- (CGFloat)windowLevel {
    window_level(env, this)
}

@end

@implementation UIViewController: UIResponder

- (id)init {
    msg![env; this initWithNibName:nil bundle:nil]
}

- (())viewWillLayoutSubviews {}
- (())viewDidLayoutSubviews {}
- (())didReceiveMemoryWarning {}
- (())viewDidUnload {}
- (())viewWillUnload {}
- (())willMoveToParentViewController:(id)_parent {}
- (())didMoveToParentViewController:(id)_parent {}
- (())updateViewConstraints {}
- (())setNeedsStatusBarAppearanceUpdate {}
- (())setAutomaticallyAdjustsScrollViewInsets:(bool)_adjusts {}
- (())setEdgesForExtendedLayout:(NSUInteger)_edges {}
- (())setModalPresentationStyle:(NSInteger)_style {}
- (())setPreferredContentSize:(CGSize)_size {}
- (bool)prefersStatusBarHidden { false }
- (NSInteger)preferredStatusBarStyle { 0 }
- (bool)shouldAutorotate { true }
- (NSUInteger)supportedInterfaceOrientations {
    0x1e // UIInterfaceOrientationMaskAll
}
- (NSInteger)interfaceOrientation {
    let application: id = msg_class![env; UIApplication sharedApplication];
    msg![env; application statusBarOrientation]
}

- (bool)isViewLoaded {
    crate::frameworks::uikit::ui_view_controller::loaded_view(env, this) != nil
}
- (id)viewIfLoaded {
    crate::frameworks::uikit::ui_view_controller::loaded_view(env, this)
}

- (())setTitle:(id)title {
    let title: id = msg![env; title copy];
    let old = std::mem::replace(&mut controller_state(env, this).title, title);
    release(env, old);
}
- (id)title {
    controller_state(env, this).title
}

- (id)parentViewController {
    controller_state(env, this).parent
}
- (bool)shouldAutomaticallyForwardAppearanceMethods { true }
- (())beginAppearanceTransition:(bool)appearing animated:(bool)animated {
    controller_state(env, this).transition = Some((appearing, animated));
    if appearing {
        msg![env; this viewWillAppear:animated]
    } else {
        msg![env; this viewWillDisappear:animated]
    }
}
- (())endAppearanceTransition {
    match controller_state(env, this).transition.take() {
        Some((true, animated)) => msg![env; this viewDidAppear:animated],
        Some((false, animated)) => msg![env; this viewDidDisappear:animated],
        None => (),
    }
}
- (id)childViewControllers {
    let children = controller_state(env, this).children.clone();
    super::foundation::vec_to_array(env, children)
}
- (())addChildViewController:(id)child {
    () = msg![env; child removeFromParentViewController];
    retain(env, child);
    controller_state(env, this).children.push(child);
    controller_state(env, child).parent = this;
    () = msg![env; child willMoveToParentViewController:this];
}
- (())removeFromParentViewController {
    let parent = std::mem::replace(&mut controller_state(env, this).parent, nil);
    if parent == nil {
        return;
    }
    controller_state(env, parent).children.retain(|&child| child != this);
    () = msg![env; this didMoveToParentViewController:nil];
    autorelease(env, this);
}

- (id)presentedViewController {
    controller_state(env, this).presented
}
- (id)presentingViewController {
    controller_state(env, this).presenting
}
- (())presentViewController:(id)controller animated:(bool)animated completion:(id)completion {
    present(env, this, controller, animated, completion)
}
- (())presentModalViewController:(id)controller animated:(bool)animated {
    present(env, this, controller, animated, nil)
}
- (())dismissViewControllerAnimated:(bool)_animated completion:(id)completion {
    dismiss(env, this, completion)
}
- (())dismissModalViewControllerAnimated:(bool)_animated {
    dismiss(env, this, nil)
}

- (id)navigationController {
    let class: Class = env.objc.get_known_class("UINavigationController", &mut env.mem);
    let mut controller = controller_state(env, this).parent;
    while controller != nil {
        if msg![env; controller isKindOfClass:class] {
            return controller;
        }
        controller = controller_state(env, controller).parent;
    }
    nil
}

@end

};

/// For use by `UINavigationController`.
pub fn set_parent_controller(env: &mut Environment, child: id, parent: id) {
    controller_state(env, child).parent = parent;
}
