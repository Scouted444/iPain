/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! The `NSCharacterSet` class cluster, including `NSMutableCharacterSet`.

use super::{ns_data, ns_string, unichar, NSRange, NSUInteger};
use crate::mem::MutVoidPtr;
use crate::objc::{
    autorelease, id, msg, msg_class, nil, objc_classes, retain, Class, ClassExports, HostObject,
    NSZonePtr,
};
use crate::Environment;
use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap};

// Unicode General Category Zs and CHARACTER TABULATION (U+0009).
const WHITESPACE_CHARACTERS: [char; 18] = [
    '\u{0020}', '\u{00A0}', '\u{1680}', '\u{2000}', '\u{2001}', '\u{2002}', '\u{2003}', '\u{2004}',
    '\u{2005}', '\u{2006}', '\u{2007}', '\u{2008}', '\u{2009}', '\u{200A}', '\u{202F}', '\u{205F}',
    '\u{3000}', '\u{0009}',
];
// The newline characters (U+000A - U+000D, U+0085, U+2028, and U+2029).
const NEWLINE_CHARACTERS: [char; 7] = [
    '\u{000A}', '\u{000B}', '\u{000C}', '\u{000D}', '\u{0085}', '\u{2028}', '\u{2029}',
];

// Unicode General Category Cc and Cf.
// TODO: This is not actually the full list of charadcters in Cc and Cf, but
// these are the ones reported from a simulator run with all `unichar`s. This
// excludes characters outside the BMP, whcih would only be needed when we
// support -longCharacterIsMember:.
const CONTROL_CHARACTERS: [char; 99] = [
    '\u{0000}', '\u{0001}', '\u{0002}', '\u{0003}', '\u{0004}', '\u{0005}', '\u{0006}', '\u{0007}',
    '\u{0008}', '\u{0009}', '\u{000A}', '\u{000B}', '\u{000C}', '\u{000D}', '\u{000E}', '\u{000F}',
    '\u{0010}', '\u{0011}', '\u{0012}', '\u{0013}', '\u{0014}', '\u{0015}', '\u{0016}', '\u{0017}',
    '\u{0018}', '\u{0019}', '\u{001A}', '\u{001B}', '\u{001C}', '\u{001D}', '\u{001E}', '\u{001F}',
    '\u{007F}', '\u{0080}', '\u{0081}', '\u{0082}', '\u{0083}', '\u{0084}', '\u{0085}', '\u{0086}',
    '\u{0087}', '\u{0088}', '\u{0089}', '\u{008A}', '\u{008B}', '\u{008C}', '\u{008D}', '\u{008E}',
    '\u{008F}', '\u{0090}', '\u{0091}', '\u{0092}', '\u{0093}', '\u{0094}', '\u{0095}', '\u{0096}',
    '\u{0097}', '\u{0098}', '\u{0099}', '\u{009A}', '\u{009B}', '\u{009C}', '\u{009D}', '\u{009E}',
    '\u{009F}', '\u{00AD}', '\u{0600}', '\u{0601}', '\u{0602}', '\u{0603}', '\u{06DD}', '\u{070F}',
    '\u{17B4}', '\u{17B5}', '\u{200B}', '\u{200C}', '\u{200D}', '\u{200E}', '\u{200F}', '\u{202A}',
    '\u{202B}', '\u{202C}', '\u{202D}', '\u{202E}', '\u{2060}', '\u{2061}', '\u{2062}', '\u{2063}',
    '\u{2064}', '\u{206A}', '\u{206B}', '\u{206C}', '\u{206D}', '\u{206E}', '\u{206F}', '\u{FEFF}',
    '\u{FFF9}', '\u{FFFA}', '\u{FFFB}',
];

/// Unicode's punctuation, roughly
const PUNCTUATION: &[(u32, u32)] = &[
    (0x21, 0x23), (0x25, 0x2a), (0x2c, 0x2f), (0x3a, 0x3b), (0x3f, 0x40), (0x5b, 0x5d),
    (0x5f, 0x5f), (0x7b, 0x7b), (0x7d, 0x7d), (0xa1, 0xa1), (0xa7, 0xa7), (0xab, 0xab),
    (0xb6, 0xb7), (0xbb, 0xbb), (0xbf, 0xbf), (0x37e, 0x37e), (0x387, 0x387), (0x55a, 0x55f),
    (0x589, 0x58a), (0x5be, 0x5be), (0x60c, 0x60d), (0x61b, 0x61f), (0x964, 0x965),
    (0x2010, 0x2027), (0x2030, 0x2043), (0x2045, 0x2051), (0x2053, 0x205e), (0x2308, 0x230b),
    (0x3001, 0x3003), (0x3008, 0x3011), (0x3014, 0x301f), (0x30fb, 0x30fb), (0xff01, 0xff03),
    (0xff05, 0xff0a), (0xff0c, 0xff0f), (0xff1a, 0xff1b), (0xff1f, 0xff20),
];
/// Unicode's symbols, roughly
const SYMBOLS: &[(u32, u32)] = &[
    (0x24, 0x24), (0x2b, 0x2b), (0x3c, 0x3e), (0x5e, 0x5e), (0x60, 0x60), (0x7c, 0x7c),
    (0x7e, 0x7e), (0xa2, 0xa6), (0xa8, 0xa9), (0xac, 0xac), (0xae, 0xb1), (0xb4, 0xb4),
    (0xb8, 0xb8), (0xd7, 0xd7), (0xf7, 0xf7), (0x2044, 0x2044), (0x2052, 0x2052),
    (0x20a0, 0x20c0), (0x2100, 0x2101), (0x2103, 0x2106), (0x2114, 0x2117), (0x2120, 0x2123),
    (0x2190, 0x2307), (0x230c, 0x2328), (0x232b, 0x2426), (0x249c, 0x24e9), (0x2500, 0x2767),
    (0x2794, 0x27c4), (0x2900, 0x2982), (0x29dc, 0x2bff), (0x3012, 0x3013), (0x1f000, 0x1faff),
];
const COMBINING: &[(u32, u32)] = &[
    (0x300, 0x36f), (0x483, 0x489), (0x591, 0x5bd), (0x64b, 0x65f), (0x1ab0, 0x1aff),
    (0x1dc0, 0x1dff), (0x20d0, 0x20f0), (0xfe00, 0xfe0f), (0xfe20, 0xfe2f),
];

/// Belongs to _touchHLE_NSCharacterSet
#[derive(Default, Clone)]
struct CharacterSetHostObject {
    /// Bits for the characters of each plane that has any
    planes: BTreeMap<u32, Box<[u64; 1024]>>,
    inverted: bool,
}
impl HostObject for CharacterSetHostObject {}
impl CharacterSetHostObject {
    fn from_chars(chars: impl IntoIterator<Item = char>) -> Self {
        let mut res = Self::default();
        for c in chars {
            res.set(c.into(), true);
        }
        res
    }
    /// All characters for which a function returns true
    fn matching(function: impl Fn(char) -> bool) -> Self {
        Self::from_chars((0..0x3_0000).filter_map(char::from_u32).filter(|&c| function(c)))
    }
    fn from_ranges(ranges: &[(u32, u32)]) -> Self {
        let mut res = Self::default();
        for &(start, end) in ranges {
            res.set_range(start, end - start + 1, true);
        }
        res
    }
    fn contains(&self, c: u32) -> bool {
        let bit = self
            .planes
            .get(&(c >> 16))
            .is_some_and(|plane| plane[(c & 0xffff) as usize / 64] >> (c % 64) & 1 != 0);
        bit ^ self.inverted
    }
    fn set(&mut self, c: u32, value: bool) {
        let value = value ^ self.inverted;
        let word = &mut self
            .planes
            .entry(c >> 16)
            .or_insert_with(|| Box::new([0; 1024]))[(c & 0xffff) as usize / 64];
        *word = *word & !(1 << (c % 64)) | (value as u64) << (c % 64);
    }
    fn set_range(&mut self, start: u32, length: u32, value: bool) {
        for c in start..start.saturating_add(length).min(0x11_0000) {
            self.set(c, value);
        }
    }
    /// Combine it with another set.
    fn combine(&mut self, other: &Self, function: impl Fn(u64, u64) -> u64) {
        let mut res = Self::default();
        for plane in 0..17 {
            let words = |set: &Self, i: usize| {
                let word = set.planes.get(&plane).map_or(0, |words| words[i]);
                if set.inverted {
                    !word
                } else {
                    word
                }
            };
            let words: Box<[u64; 1024]> =
                Box::new(std::array::from_fn(|i| function(words(self, i), words(other, i))));
            if words.iter().any(|&word| word != 0) {
                res.planes.insert(plane, words);
            }
        }
        *self = res;
    }
    fn is_empty(&self) -> bool {
        !self.inverted && self.planes.values().all(|plane| plane.iter().all(|&word| word == 0))
    }
}

/// Get a set that might be of a class that isn't ours, like Swift's.
fn get_set(env: &mut Environment, set: id) -> CharacterSetHostObject {
    if let Some(object) = env
        .objc
        .get_host_object(set)
        .and_then(|object| object.as_any().downcast_ref::<CharacterSetHostObject>())
    {
        return object.clone();
    }
    let mut res = CharacterSetHostObject::default();
    for c in 0..=unichar::MAX {
        if msg![env; set characterIsMember:c] {
            res.set(c.into(), true);
        }
    }
    res
}
fn new_set(env: &mut Environment, class: Class, set: CharacterSetHostObject) -> id {
    let new: id = msg![env; class alloc];
    *env.objc.borrow_mut(new) = set;
    autorelease(env, new)
}
/// Same, but it's only made once per name.
fn predefined(
    env: &mut Environment,
    class: Class,
    name: &'static str,
    make: impl FnOnce() -> CharacterSetHostObject,
) -> id {
    thread_local! {
        static CACHE: RefCell<HashMap<&'static str, CharacterSetHostObject>> = Default::default();
    }
    let set = CACHE.with_borrow_mut(|cache| cache.entry(name).or_insert_with(make).clone());
    new_set(env, class, set)
}
fn url_set(env: &mut Environment, class: Class, name: &'static str, extra: &str) -> id {
    let is_allowed = |c: char| c.is_ascii_alphanumeric() || "-._~!$&'()*+,;=".contains(c);
    predefined(env, class, name, || {
        CharacterSetHostObject::matching(|c| is_allowed(c) || extra.contains(c))
    })
}

pub const CLASSES: ClassExports = objc_classes! {

(env, this, _cmd);

// NSCharacterSet is an abstract class. A subclass must provide:
// - (bool)characterIsMember:(unichar)character
// We can pick whichever subclass we want for the various alloc methods.
// For the time being, that will always be _touchHLE_NSCharacterSet.
@implementation NSCharacterSet: NSObject

+ (id)allocWithZone:(NSZonePtr)zone {
    // NSCharacterSet might be subclassed by something which needs
    // allocWithZone: to have the normal behaviour.
    if this == env.objc.get_known_class("NSCharacterSet", &mut env.mem) {
        msg_class![env; _touchHLE_NSCharacterSet allocWithZone:zone]
    } else {
        env.objc.alloc_object(this, Box::<CharacterSetHostObject>::default(), &mut env.mem)
    }
}

// These don't have corresponding init methods for some reason.
+ (id)characterSetWithCharactersInString:(id)string { // NSString*
    let string = ns_string::to_rust_string(env, string);
    new_set(env, this, CharacterSetHostObject::from_chars(string.chars()))
}
+ (id)characterSetWithRange:(NSRange)range {
    let mut set = CharacterSetHostObject::default();
    set.set_range(range.location, range.length, true);
    new_set(env, this, set)
}
+ (id)characterSetWithBitmapRepresentation:(id)data { // NSData*
    let bytes = ns_data::to_rust_slice(env, data).to_vec();
    let mut set = CharacterSetHostObject::default();
    for (i, byte) in bytes.iter().take(8192).enumerate() {
        for bit in (0..8).filter(|bit| byte >> bit & 1 != 0) {
            set.set(i as u32 * 8 + bit, true);
        }
    }
    for plane in bytes.get(8192..).unwrap_or_default().chunks_exact(8193) {
        for (i, byte) in plane[1..].iter().enumerate() {
            for bit in (0..8).filter(|bit| byte >> bit & 1 != 0) {
                set.set(u32::from(plane[0]) << 16 | (i as u32 * 8 + bit), true);
            }
        }
    }
    new_set(env, this, set)
}

+ (id)newlineCharacterSet {
    new_set(env, this, CharacterSetHostObject::from_chars(NEWLINE_CHARACTERS))
}
+ (id)whitespaceCharacterSet {
    new_set(env, this, CharacterSetHostObject::from_chars(WHITESPACE_CHARACTERS))
}
+ (id)whitespaceAndNewlineCharacterSet {
    let characters = NEWLINE_CHARACTERS.into_iter().chain(WHITESPACE_CHARACTERS);
    new_set(env, this, CharacterSetHostObject::from_chars(characters))
}
+ (id)controlCharacterSet {
    new_set(env, this, CharacterSetHostObject::from_chars(CONTROL_CHARACTERS))
}
+ (id)decimalDigitCharacterSet {
    let ranges = [0x30, 0x660, 0x6f0, 0x966, 0x9e6, 0xe50, 0xff10].map(|zero| (zero, zero + 9));
    new_set(env, this, CharacterSetHostObject::from_ranges(&ranges))
}
+ (id)letterCharacterSet {
    predefined(env, this, "letter", || CharacterSetHostObject::matching(char::is_alphabetic))
}
+ (id)alphanumericCharacterSet {
    predefined(env, this, "alphanumeric", || CharacterSetHostObject::matching(char::is_alphanumeric))
}
+ (id)lowercaseLetterCharacterSet {
    predefined(env, this, "lowercase", || CharacterSetHostObject::matching(char::is_lowercase))
}
+ (id)uppercaseLetterCharacterSet {
    predefined(env, this, "uppercase", || CharacterSetHostObject::matching(char::is_uppercase))
}
+ (id)capitalizedLetterCharacterSet {
    new_set(env, this, CharacterSetHostObject::from_chars(['\u{1c5}', '\u{1c8}', '\u{1cb}', '\u{1f2}']))
}
+ (id)punctuationCharacterSet {
    new_set(env, this, CharacterSetHostObject::from_ranges(PUNCTUATION))
}
+ (id)symbolCharacterSet {
    new_set(env, this, CharacterSetHostObject::from_ranges(SYMBOLS))
}
+ (id)nonBaseCharacterSet {
    new_set(env, this, CharacterSetHostObject::from_ranges(COMBINING))
}
+ (id)decomposableCharacterSet {
    new_set(env, this, CharacterSetHostObject::from_ranges(&[(0xc0, 0xc5), (0xc7, 0xcf), (0xd1, 0xd6), (0xd9, 0xdd), (0xe0, 0xe5), (0xe7, 0xef), (0xf1, 0xf6), (0xf9, 0xfd), (0x100, 0x17e), (0xac00, 0xd7a3)]))
}
+ (id)illegalCharacterSet {
    new_set(env, this, CharacterSetHostObject::from_ranges(&[(0xfdd0, 0xfdef), (0xfffe, 0xffff)]))
}
+ (id)URLUserAllowedCharacterSet { url_set(env, this, "user", "") }
+ (id)URLPasswordAllowedCharacterSet { url_set(env, this, "password", "") }
+ (id)URLHostAllowedCharacterSet { url_set(env, this, "host", ":[]") }
+ (id)URLPathAllowedCharacterSet { url_set(env, this, "path", ":@/") }
+ (id)URLQueryAllowedCharacterSet { url_set(env, this, "query", ":@/?") }
+ (id)URLFragmentAllowedCharacterSet { url_set(env, this, "fragment", ":@/?") }

- (id)copyWithZone:(NSZonePtr)_zone {
    retain(env, this)
}
- (id)mutableCopyWithZone:(NSZonePtr)_zone {
    let set = get_set(env, this);
    let class = env.objc.get_known_class("NSMutableCharacterSet", &mut env.mem);
    let new = new_set(env, class, set);
    retain(env, new)
}
- (id)invertedSet {
    let mut set = get_set(env, this);
    set.inverted = !set.inverted;
    let class = env.objc.get_known_class("NSCharacterSet", &mut env.mem);
    new_set(env, class, set)
}
- (bool)longCharacterIsMember:(u32)c {
    if env.objc.get_host_object(this).is_none() {
        return c <= 0xffff && msg![env; this characterIsMember:(c as unichar)];
    }
    env.objc.borrow::<CharacterSetHostObject>(this).contains(c)
}
- (bool)isSupersetOfSet:(id)other {
    let mut other = get_set(env, other);
    other.combine(&get_set(env, this), |other, this| other & !this);
    other.is_empty()
}
- (bool)hasMemberInPlane:(u8)plane {
    let set = get_set(env, this);
    let words = set.planes.get(&plane.into());
    if set.inverted {
        words.is_none_or(|words| words.iter().any(|&word| word != !0))
    } else {
        words.is_some_and(|words| words.iter().any(|&word| word != 0))
    }
}
- (id)bitmapRepresentation {
    let mut set = get_set(env, this);
    set.combine(&CharacterSetHostObject::default(), |a, _| a);
    let mut bytes = Vec::new();
    for plane in 0..17 {
        let words = set.planes.get(&plane);
        if plane != 0 {
            if words.is_none() {
                continue;
            }
            bytes.push(plane as u8);
        }
        match words {
            Some(words) => bytes.extend(words.iter().flat_map(|word| word.to_le_bytes())),
            None => bytes.extend([0; 8192]),
        }
    }
    let length = bytes.len() as NSUInteger;
    let buffer: MutVoidPtr = env.mem.alloc(length);
    env.mem.bytes_at_mut(buffer.cast(), length).copy_from_slice(&bytes);
    msg_class![env; NSData dataWithBytesNoCopy:buffer length:length]
}
- (bool)isEqual:(id)other {
    let class = env.objc.get_known_class("NSCharacterSet", &mut env.mem);
    if other == nil || !msg![env; other isKindOfClass:class] {
        return false;
    }
    let mut set = get_set(env, this);
    set.combine(&get_set(env, other), |a, b| a ^ b);
    set.is_empty()
}
- (NSUInteger)hash {
    let mut set = get_set(env, this);
    set.combine(&CharacterSetHostObject::default(), |a, _| a);
    let words: Vec<u64> = set.planes.values().flat_map(|plane| plane.iter().copied()).collect();
    super::hash_helper(&words)
}

@end

// NSMutableCharacterSet defines no primitive methods. Subclasses must
// implement all methods declared by this class in addition to the
// primitives of NSCharacterSet. They must also implement mutableCopyWithZone:.
@implementation NSMutableCharacterSet: NSCharacterSet

+ (id)allocWithZone:(NSZonePtr)_zone {
    env.objc.alloc_object(this, Box::<CharacterSetHostObject>::default(), &mut env.mem)
}

- (id)copyWithZone:(NSZonePtr)_zone {
    let set = get_set(env, this);
    let class = env.objc.get_known_class("NSCharacterSet", &mut env.mem);
    let new = new_set(env, class, set);
    retain(env, new)
}
- (bool)characterIsMember:(unichar)code_unit {
    env.objc.borrow::<CharacterSetHostObject>(this).contains(code_unit.into())
}
- (())addCharactersInRange:(NSRange)range {
    env.objc.borrow_mut::<CharacterSetHostObject>(this).set_range(range.location, range.length, true);
}
- (())removeCharactersInRange:(NSRange)range {
    env.objc.borrow_mut::<CharacterSetHostObject>(this).set_range(range.location, range.length, false);
}
- (())addCharactersInString:(id)string { // NSString *
    let string = ns_string::to_rust_string(env, string);
    let set: &mut CharacterSetHostObject = env.objc.borrow_mut(this);
    for c in string.chars() {
        set.set(c.into(), true);
    }
}
- (())removeCharactersInString:(id)string { // NSString *
    let string = ns_string::to_rust_string(env, string);
    let set: &mut CharacterSetHostObject = env.objc.borrow_mut(this);
    for c in string.chars() {
        set.set(c.into(), false);
    }
}
- (())formUnionWithCharacterSet:(id)other {
    let other = get_set(env, other);
    env.objc.borrow_mut::<CharacterSetHostObject>(this).combine(&other, |a, b| a | b);
}
- (())formIntersectionWithCharacterSet:(id)other {
    let other = get_set(env, other);
    env.objc.borrow_mut::<CharacterSetHostObject>(this).combine(&other, |a, b| a & b);
}
- (())invert {
    let set: &mut CharacterSetHostObject = env.objc.borrow_mut(this);
    set.inverted = !set.inverted;
}

@end

// Our private subclass that is the single implementation of NSCharacterSet for
// the time being.
@implementation _touchHLE_NSCharacterSet: NSCharacterSet

+ (id)allocWithZone:(NSZonePtr)_zone {
    env.objc.alloc_object(this, Box::<CharacterSetHostObject>::default(), &mut env.mem)
}

// TODO: initWithCoder:

- (bool)characterIsMember:(unichar)code_unit {
    env.objc.borrow::<CharacterSetHostObject>(this).contains(code_unit.into())
}

@end

};
