/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
// Declarations of many methods for every object, so that the files that fill in
// the less common parts of Foundation don't have to repeat them.
#pragma once
#import "internal.h"
@class NSCharacterSet, NSURL, NSTimer; id objc_msgSend(id, SEL, ...);
@interface NSIndexSet : NSObject
@end
@interface NSScanner : NSObject
@end
@interface NSEnumerator : NSObject
- (id)nextObject;
@end
@interface NSObject (IPAny)
- (NSUInteger)unsignedIntegerValue; - (unsigned long long)unsignedLongLongValue; - (const char *)objCType; - (NSString *)stringValue;
- (void)setString:(NSString *)s; - (void)replaceCharactersInRange:(NSRange)r withString:(NSString *)s; - (NSUInteger)replaceOccurrencesOfString:(NSString *)a withString:(NSString *)b options:(NSUInteger)o range:(NSRange)r;
- (void)encodeObject:(id)o forKey:(NSString *)k; - (id)decodeObjectForKey:(NSString *)k; - (void)encodeBytes:(const void *)b length:(NSUInteger)n forKey:(NSString *)k; - (const void *)decodeBytesForKey:(NSString *)k returnedLength:(NSUInteger *)n; - (NSInteger)decodeIntegerForKey:(NSString *)k; - (void)encodeInteger:(NSInteger)i forKey:(NSString *)k;
- (id)performSelector:(SEL)s withObject:(id)o; + (id)performSelector:(SEL)s withObject:(id)o; - (NSUInteger)count; - (BOOL)containsObject:(id)o; - (void)addObject:(id)o; - (void)removeObject:(id)o; + (id)stringWithString:(NSString *)s; - (id)initWithDictionary:(NSDictionary *)d; - (id)initWithDictionary:(NSDictionary *)d copyItems:(BOOL)c; + (id)dictionaryWithDictionary:(NSDictionary *)d; - (void)addEntriesFromDictionary:(NSDictionary *)d; - (NSArray *)arrayByAddingObjectsFromArray:(NSArray *)a; + (id)arrayWithArray:(NSArray *)a; - (NSEnumerator *)keyEnumerator; - (NSEnumerator *)objectEnumerator; - (id)initWithArray:(id)a; - (NSArray *)allValues;
+ (id)set; + (id)setWithArray:(NSArray *)a; - (NSArray *)allObjects; - (id)anyObject; - (id)member:(id)o; - (void)unionSet:(id)s; - (void)exchangeObjectAtIndex:(NSUInteger)i withObjectAtIndex:(NSUInteger)j; - (void)replaceObjectAtIndex:(NSUInteger)i withObject:(id)o;
- (NSUInteger)indexOfObjectIdenticalTo:(id)o; - (NSUInteger)firstIndex; - (NSUInteger)lastIndex; - (NSUInteger)indexGreaterThanIndex:(NSUInteger)i; - (void)enumerateIndexesUsingBlock:(void (^)(NSUInteger, BOOL *))b; + (id)indexSet; - (void)addIndex:(NSUInteger)i; - (BOOL)containsIndex:(NSUInteger)i; - (BOOL)evaluateWithObject:(id)o; - (NSInteger)compareObject:(id)a toObject:(id)b; - (NSArray *)sortedArrayUsingComparator:(NSInteger (^)(id, id))c; - (NSArray *)sortedArrayUsingDescriptors:(NSArray *)d; - (NSArray *)sortedArrayUsingSelector:(SEL)s;
- (NSString *)substringToIndex:(NSUInteger)i; - (NSString *)stringByAppendingPathExtension:(NSString *)e; - (BOOL)createDirectoryAtPath:(NSString *)p withIntermediateDirectories:(BOOL)b attributes:(NSDictionary *)d error:(NSError **)e; - (BOOL)characterIsMember:(unsigned short)c; - (NSDictionary *)dictionaryRepresentation; - (void)removeObjectForKey:(id)k; - (void)invoke; - (BOOL)isValid; - (NSTimeInterval)timeInterval; - (NSDate *)fireDate; - (void)setFireDate:(NSDate *)d; + (id)timerWithTimeInterval:(NSTimeInterval)t target:(id)o selector:(SEL)s userInfo:(id)u repeats:(BOOL)r; - (id)timerWithTimeInterval:(NSTimeInterval)t target:(id)o selector:(SEL)s userInfo:(id)u repeats:(BOOL)r; + (NSDate *)dateWithTimeIntervalSinceReferenceDate:(NSTimeInterval)t;
- (NSString *)path; - (BOOL)writeToFile:(NSString *)p atomically:(BOOL)a; - (id)initWithContentsOfFile:(NSString *)p; - (NSURL *)initFileURLWithPath:(NSString *)p; - (NSString *)lastPathComponent; - (NSString *)query; - (NSString *)host; - (NSString *)scheme;
- (NSString *)string; - (NSUInteger)scanLocation; - (void)setScanLocation:(NSUInteger)i; - (NSCharacterSet *)charactersToBeSkipped; - (NSString *)uppercaseString; - (NSString *)lowercaseString; - (NSString *)capitalizedString; - (NSRange)lineRangeForRange:(NSRange)r; - (NSString *)stringByExpandingTildeInPath; - (NSArray *)pathComponents; - (NSString *)stringByRemovingPercentEncoding; - (NSData *)dataUsingEncoding:(NSUInteger)e; - (NSUInteger)lengthOfBytesUsingEncoding:(NSUInteger)e; - (id)initWithBytes:(const void *)b length:(NSUInteger)n encoding:(NSUInteger)e; - (BOOL)getCString:(char *)b maxLength:(NSUInteger)n encoding:(NSUInteger)e; - (CGSize)sizeWithFont:(UIFont *)f constrainedToSize:(CGSize)s; - (id)mutableCopy; - (NSString *)base64EncodedStringWithOptions:(NSUInteger)o; - (id)initWithBase64EncodedString:(NSString *)s options:(NSUInteger)o; - (NSData *)subdataWithRange:(NSRange)r;
- (NSString *)resourcePath; - (NSString *)builtInPlugInsPath; - (NSArray *)URLsForResourcesWithExtension:(NSString *)e subdirectory:(NSString *)d localization:(NSString *)l; - (NSArray *)pathsForResourcesOfType:(NSString *)t inDirectory:(NSString *)d; - (NSDictionary *)attributesOfItemAtPath:(NSString *)p error:(NSError **)e; - (NSArray *)contentsOfDirectoryAtURL:(NSURL *)u includingPropertiesForKeys:(NSArray *)k options:(NSUInteger)o error:(NSError **)e; - (BOOL)fileExistsAtPath:(NSString *)p isDirectory:(BOOL *)d; - (NSData *)contentsAtPath:(NSString *)p; - (id)enumeratorAtPath:(NSString *)p; - (BOOL)removeItemAtPath:(NSString *)p error:(NSError **)e; - (BOOL)copyItemAtPath:(NSString *)a toPath:(NSString *)b error:(NSError **)e; - (BOOL)moveItemAtPath:(NSString *)a toPath:(NSString *)b error:(NSError **)e; - (BOOL)isReadableFileAtPath:(NSString *)p;
- (void)performSelector:(SEL)s withObject:(id)o afterDelay:(double)d; - (void)performSelectorOnMainThread:(SEL)s withObject:(id)o waitUntilDone:(BOOL)w; - (id)valueForKey:(NSString *)k; - (void)setValue:(id)v forKey:(NSString *)k; - (id)valueForKeyPath:(NSString *)k; - (id)archivedDataWithRootObject:(id)o; + (id)archivedDataWithRootObject:(id)o; + (id)unarchiveObjectWithData:(NSData *)d; - (id)initForReadingWithData:(NSData *)d; - (void)finishEncoding; - (NSData *)encodedData;
- (void)removeObjectsForKeys:(NSArray *)a; - (id)firstObject; - (NSTimeInterval)timeIntervalSinceNow; + (id)dateWithTimeIntervalSinceNow:(NSTimeInterval)t; + (id)dataWithData:(NSData *)d; - (NSString *)name; - (void)setName:(NSString *)s; - (NSArray *)symbols; - (id)userInfo;
@end
int strncmp(const char *, const char *, unsigned long);
const char *NSGetSizeAndAlignment(const char *, NSUInteger *, NSUInteger *);
id objc_getAssociatedObject(id, const void *); void objc_setAssociatedObject(id, const void *, id, unsigned long); Class object_getClass(id); SEL sel_registerName(const char *);
#define STORED(o, key) objc_getAssociatedObject(o, sel_registerName(key))
#define STORE(o, key, value) objc_setAssociatedObject(o, sel_registerName(key), value, 0x301)
