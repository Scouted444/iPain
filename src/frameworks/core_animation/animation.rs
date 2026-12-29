/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! Functions, traits, and all kinds of things to assist with bridging the gap
//! between guest and host when it comes to animations in Core Animation.
//! Based in Apple's documented behavior for Core Animation, although not an
//! exact match.
//! References:
//! - Core Animation Programming Guide
//!   <https://developer.apple.com/library/archive/documentation/Cocoa/Conceptual/CoreAnimation_guide/Introduction/Introduction.html>
//! - List of Animatable properties
//!   <https://developer.apple.com/library/archive/documentation/Cocoa/Conceptual/CoreAnimation_guide/AnimatableProperties/AnimatableProperties.html#//apple_ref/doc/uid/TP40004514-CH11-SW2>
//! - Animation timing behavior, layers' local time, autoreverses, etc.
//!   <https://developer.apple.com/library/archive/documentation/Cocoa/Conceptual/CoreAnimation_guide/AdvancedAnimationTricks/AdvancedAnimationTricks.html>
//! - Algorithm for choosing interpolation values
//!   <https://developer.apple.com/documentation/quartzcore/cabasicanimation?language=objc>
use std::ops::Sub;

use crate::frameworks::core_animation::ca_animation::{
    get_animation_start_time, kCAFillModeBackwards, kCAFillModeBoth, kCAFillModeForwards,
    CAMediaTimingFillMode,
};
use crate::frameworks::core_animation::ca_layer::remove_anonymous_animation;
use crate::frameworks::core_animation::{ca_layer::CALayerHostObject, CACurrentMediaTime};
use crate::frameworks::core_foundation::time::CFTimeInterval;
use crate::frameworks::core_graphics::cg_affine_transform::CGAffineTransform;
use crate::frameworks::core_graphics::cg_color::CGColorHostObject;
use crate::frameworks::foundation::ns_string::{from_rust_string, to_rust_string};
use crate::objc::{id, msg, nil, release, retain};
use crate::Environment;

#[derive(Default)]
pub struct State {
    started_animations: Vec<id>,
    finished_animations: Vec<(id, id, bool, bool, Option<String>)>,
}
impl State {
    pub fn create_presentation_layer(
        &mut self,
        env: &mut Environment,
        layer: id,
    ) -> CALayerHostObject {
        // Clone given layer
        let original = env.objc.borrow_mut::<CALayerHostObject>(layer);
        // This can be very large, and the compositor gets it from the original.
        let pixels = original.presented_pixels.take();
        let mut presentation = original.clone();
        original.presented_pixels = pixels;

        // Loop over all animations and set the presentation layer's values
        let named_animations: Vec<(Option<String>, id)> = presentation
            .animations
            .iter()
            .map(|(key, anim)| (Some(key.clone()), *anim))
            .collect();
        let anonymous_animations: Vec<(Option<String>, id)> = presentation
            .anonymous_animations
            .iter()
            .map(|anim| (None, *anim))
            .collect();

        for (key, animation) in
            Iterator::chain(named_animations.iter(), anonymous_animations.iter())
        {
            let animation = *animation;

            let fill_mode: CAMediaTimingFillMode = msg![env; animation fillMode];
            let fill_mode = to_rust_string(env, fill_mode);

            // TODO: Convert to local time
            let current_time = CACurrentMediaTime(env);
            let begin_time: CFTimeInterval = msg![env; animation beginTime];
            let start_time = get_animation_start_time(env, animation);

            if current_time >= begin_time {
                if start_time.is_none() {
                    // Animation started but isn't marked as such
                    start_time.replace(current_time);
                    self.started_animations.push(animation);
                }
            } else if fill_mode != kCAFillModeBackwards && fill_mode != kCAFillModeBoth {
                continue;
            }

            let effective_begin_time = start_time.unwrap_or(begin_time);

            if let Some(key) = key {
                log_dbg!(
                    "Animate CALayer {:?} animation {} {:?}",
                    layer,
                    key,
                    animation
                );
            } else {
                log_dbg!("Animate CALayer {:?} animation {:?}", layer, animation);
            }

            let repeat_count: f32 = msg![env; animation repeatCount];
            assert!(repeat_count >= 0.0);
            // Setting [repeatCount] to greatestFiniteMagnitude will cause
            // the animation to repeat forever.
            let effective_repeat_count = if repeat_count == f32::MAX {
                f32::INFINITY
            } else if repeat_count == 0.0 {
                1.0
            } else {
                repeat_count
            };

            let duration: CFTimeInterval = msg![env; animation duration];
            let current_repeat = (((current_time - effective_begin_time).max(0.0) / duration)
                as f32)
                .min(effective_repeat_count);

            let mut progress = current_repeat.fract();

            let autoreverses: bool = msg![env; animation autoreverses];
            if autoreverses {
                // From the docs:
                // Setting the repeat count to a whole number (such as 1.0) for
                // an autoreversing animation causes the animation to stop on
                // its starting value.
                // Adding an extra half step (such as a repeat count of 1.5)
                // causes the animation to stop on its end value
                progress = ((progress * 2.0 - 1.0).abs() - 1.0).abs();
            }

            let timing_function: id = msg![env; animation timingFunction];
            let interpolation_amount: f32 = msg![env; timing_function _solveForInput: progress];

            if current_repeat >= effective_repeat_count {
                let removed_on_completion: bool = msg![env; animation isRemovedOnCompletion];
                self.finished_animations.push((
                    layer,
                    animation,
                    true,
                    removed_on_completion,
                    key.to_owned(),
                ));
                if fill_mode != kCAFillModeForwards && fill_mode != kCAFillModeBoth {
                    continue;
                }
            }

            // Assuming all animations here are CABasicAnimation
            // TODO: Handle other types of animations

            let from_value: id = msg![env; animation fromValue];
            let to_value: id = msg![env; animation toValue];
            let by_value: id = msg![env; animation byValue];

            // Update values only in the presentation layer
            let key_path: id = msg![env; animation keyPath];
            let key_path = to_rust_string(env, key_path);
            // Only these properties are animatable
            // TODO: Implement for all properties
            match &*key_path {
                "anchorPoint" => {
                    let from_value =
                        id_as_option(from_value).map(|obj| msg![env; obj CGPointValue]);
                    let to_value = id_as_option(to_value).map(|obj| msg![env; obj CGPointValue]);
                    let by_value = id_as_option(by_value).map(|obj| msg![env; obj CGPointValue]);
                    let (from_value, by_value) = get_from_and_by_values(
                        Some(presentation.anchor_point),
                        from_value,
                        to_value,
                        by_value,
                    );
                    presentation.anchor_point = from_value + by_value * interpolation_amount;
                }
                "backgroundColor" => {
                    let from_value = id_as_option(from_value)
                        .map(|obj| *env.objc.borrow::<CGColorHostObject>(obj));
                    let to_value = id_as_option(to_value)
                        .map(|obj| *env.objc.borrow::<CGColorHostObject>(obj));
                    let by_value = id_as_option(by_value)
                        .map(|obj| *env.objc.borrow::<CGColorHostObject>(obj));
                    let (from_value, by_value) = get_from_and_by_values(
                        presentation.background_color,
                        from_value,
                        to_value,
                        by_value,
                    );
                    presentation.background_color =
                        Some(from_value + by_value * interpolation_amount)
                }
                "bounds" => {
                    let from_value = id_as_option(from_value).map(|obj| msg![env; obj CGRectValue]);
                    let to_value = id_as_option(to_value).map(|obj| msg![env; obj CGRectValue]);
                    let by_value = id_as_option(by_value).map(|obj| msg![env; obj CGRectValue]);
                    let (from_value, by_value) = get_from_and_by_values(
                        Some(presentation.bounds),
                        from_value,
                        to_value,
                        by_value,
                    );
                    presentation.bounds = from_value + by_value * interpolation_amount;
                }
                "cornerRadius" => {
                    let from_value = id_as_option(from_value).map(|obj| msg![env; obj floatValue]);
                    let to_value = id_as_option(to_value).map(|obj| msg![env; obj floatValue]);
                    let by_value = id_as_option(by_value).map(|obj| msg![env; obj floatValue]);
                    let (from_value, by_value) = get_from_and_by_values(
                        Some(presentation.corner_radius),
                        from_value,
                        to_value,
                        by_value,
                    );
                    presentation.corner_radius = from_value + by_value * interpolation_amount;
                }
                "hidden" => {
                    let from_value = id_as_option(from_value)
                        .map(|obj| msg![env; obj boolValue])
                        .map(|val: bool| val as i32 as f32);
                    let to_value = id_as_option(to_value)
                        .map(|obj| msg![env; obj boolValue])
                        .map(|val: bool| val as i32 as f32);
                    let by_value = id_as_option(by_value)
                        .map(|obj| msg![env; obj boolValue])
                        .map(|val: bool| val as i32 as f32);
                    let (from_value, by_value) = get_from_and_by_values(
                        Some(presentation.hidden as i32 as f32),
                        from_value,
                        to_value,
                        by_value,
                    );
                    presentation.hidden = (from_value + by_value * interpolation_amount) > 0.5;
                }
                "opacity" => {
                    let from_value = id_as_option(from_value).map(|obj| msg![env; obj floatValue]);
                    let to_value = id_as_option(to_value).map(|obj| msg![env; obj floatValue]);
                    let by_value = id_as_option(by_value).map(|obj| msg![env; obj floatValue]);
                    let (from_value, by_value) = get_from_and_by_values(
                        Some(presentation.opacity),
                        from_value,
                        to_value,
                        by_value,
                    );
                    presentation.opacity = from_value + by_value * interpolation_amount;
                }
                "position" => {
                    let from_value =
                        id_as_option(from_value).map(|obj| msg![env; obj CGPointValue]);
                    let to_value = id_as_option(to_value).map(|obj| msg![env; obj CGPointValue]);
                    let by_value = id_as_option(by_value).map(|obj| msg![env; obj CGPointValue]);
                    let (from_value, by_value) = get_from_and_by_values(
                        Some(presentation.position),
                        from_value,
                        to_value,
                        by_value,
                    );
                    presentation.position = from_value + by_value * interpolation_amount;
                }
                "affineTransform" | "transform" => {
                    let current = presentation.affine_transform;
                    let mut get = |obj: id| {
                        if obj == nil {
                            current
                        } else {
                            msg![env; obj CGAffineTransformValue]
                        }
                    };
                    let (from_value, to_value) = (get(from_value), get(to_value));
                    presentation.affine_transform =
                        interpolate_transforms(from_value, to_value, interpolation_amount);
                }
                "position.x"
                | "position.y"
                | "transform.scale"
                | "transform.rotation"
                | "transform.rotation.z"
                | "transform.translation.x"
                | "transform.translation.y" => {
                    let mut get = |obj: id| (obj != nil).then(|| msg![env; obj floatValue]);
                    let (from_value, to_value, by_value) =
                        (get(from_value), get(to_value), get(by_value));
                    let current = match &*key_path {
                        "position.x" => presentation.position.x,
                        "position.y" => presentation.position.y,
                        "transform.scale" => 1.0,
                        _ => 0.0,
                    };
                    let (from_value, by_value) =
                        get_from_and_by_values(Some(current), from_value, to_value, by_value);
                    let value: f32 = from_value + by_value * interpolation_amount;
                    let transform = match &*key_path {
                        "position.x" => {
                            presentation.position.x = value;
                            continue;
                        }
                        "position.y" => {
                            presentation.position.y = value;
                            continue;
                        }
                        "transform.scale" => CGAffineTransform::make_scale(value, value),
                        "transform.translation.x" => {
                            CGAffineTransform::make_translation(value, 0.0)
                        }
                        "transform.translation.y" => {
                            CGAffineTransform::make_translation(0.0, value)
                        }
                        _ => CGAffineTransform::make_rotation(value),
                    };
                    presentation.affine_transform =
                        transform.concat(presentation.affine_transform);
                }
                _ => crate::modern::report_missing(format!("animation of {key_path}")),
            }
        }

        presentation
    }

    pub fn update_started_and_finished_animations(self, env: &mut Environment) {
        for animation in self.started_animations {
            let delegate = msg![env; animation delegate];
            if env.objc.object_has_method_named(&env.mem, delegate, "animationDidStart:") {
                () = msg![env; delegate animationDidStart: animation];
            }
        }

        for (layer, ..) in &self.finished_animations {
            retain(env, *layer);
        }
        for (layer, animation, finished, removed_on_completion, key) in self.finished_animations {
            let delegate = msg![env; animation delegate];
            if env.objc.object_has_method_named(
                &env.mem,
                delegate,
                "animationDidStop:finished:",
            ) {
                () = msg![env; delegate animationDidStop: animation finished: finished];
            }

            if removed_on_completion {
                if let Some(key) = key {
                    let key = from_rust_string(env, key);
                    () = msg![env; layer removeAnimationForKey: key];
                } else {
                    remove_anonymous_animation(env, layer, animation);
                }
            }

            release(env, layer);
        }
    }
}

/// Interpolating each element of a matrix would make things shrink while they
/// rotate, so split it up into rotation, scale and shear.
fn interpolate_transforms(
    from: CGAffineTransform,
    to: CGAffineTransform,
    amount: f32,
) -> CGAffineTransform {
    fn decompose(CGAffineTransform { a, b, c, d, tx, ty }: CGAffineTransform) -> [f32; 6] {
        let scale_x = a.hypot(b);
        if scale_x == 0.0 {
            return [0.0, 0.0, 0.0, c.hypot(d), tx, ty];
        }
        let shear = (a * c + b * d) / scale_x;
        let scale_y = (a * d - b * c) / scale_x;
        [b.atan2(a), scale_x, shear, scale_y, tx, ty]
    }
    let mut from = decompose(from);
    let to = decompose(to);
    // Take the shortest way around.
    use std::f32::consts::{PI, TAU};
    if to[0] - from[0] > PI {
        from[0] += TAU;
    } else if from[0] - to[0] > PI {
        from[0] -= TAU;
    }
    let mut res = [0.0; 6];
    for (res, (from, to)) in res.iter_mut().zip(from.into_iter().zip(to)) {
        *res = from + (to - from) * amount;
    }
    let [angle, scale_x, shear, scale_y, tx, ty] = res;
    let (sin, cos) = angle.sin_cos();
    CGAffineTransform {
        a: cos * scale_x,
        b: sin * scale_x,
        c: cos * shear - sin * scale_y,
        d: sin * shear + cos * scale_y,
        tx,
        ty,
    }
}

fn get_from_and_by_values<T>(
    current_value: Option<T>,
    from_value: Option<T>,
    to_value: Option<T>,
    by_value: Option<T>,
) -> (T, T)
where
    T: Copy + Sub<Output = T>,
{
    if from_value.is_some() && to_value.is_some() && by_value.is_some() {
        panic!("Cannot specify all three of fromValue, toValue, and byValue");
    } else if let (Some(from_value), Some(to_value)) = (from_value, to_value) {
        let by_value = to_value - from_value.to_owned();
        (from_value, by_value)
    } else if let (Some(from_value), Some(by_value)) = (from_value, by_value) {
        (from_value.to_owned(), by_value.to_owned())
    } else if let (Some(to_value), Some(by_value)) = (to_value, by_value) {
        let from_value = to_value - by_value;
        (from_value, by_value.to_owned())
    } else if let Some(from_value) = from_value {
        let by_value = current_value.unwrap() - from_value;
        (from_value.to_owned(), by_value)
    } else if let Some(to_value) = to_value {
        let from_value = current_value.unwrap();
        let by_value = to_value - from_value;
        (from_value.to_owned(), by_value)
    } else if let Some(by_value) = by_value {
        let from_value = current_value.unwrap();
        (from_value.to_owned(), by_value.to_owned())
    } else {
        // TODO: All properties are nil. Interpolates between the previous
        // value of keyPath in the target layer’s presentation layer and the
        // current value of keyPath in the target layer’s presentation layer.
        unimplemented!()
    }
}

fn id_as_option(value: id) -> Option<id> {
    if value == nil {
        None
    } else {
        Some(value)
    }
}
