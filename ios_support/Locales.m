/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
// How numbers and money are written in different places, and what languages and
// countries are called. Just the most common ones; everything else is like in
// the United States. The emulator has the rest of NSLocale.
#import "internal.h"
@interface NSLocale : NSObject
+ (instancetype)alloc; - (instancetype)initWithLocaleIdentifier:(NSString *)i; - (NSString *)localeIdentifier; - (id)objectForKey:(NSString *)k;
@end
extern NSString *const NSLocaleLanguageCode, *const NSLocaleCountryCode;

struct language { const char *code, *name, *own, *decimal, *group; };
static const struct language languages[] = {
	{"en", "English", "English", ".", ","}, {"de", "German", "Deutsch", ",", "."}, {"fr", "French", "français", ",", "\u202f"}, {"es", "Spanish", "español", ",", "."},
	{"it", "Italian", "italiano", ",", "."}, {"pt", "Portuguese", "português", ",", "."}, {"nl", "Dutch", "Nederlands", ",", "."}, {"sv", "Swedish", "svenska", ",", "\u00a0"},
	{"da", "Danish", "dansk", ",", "."}, {"nb", "Norwegian Bokmål", "norsk bokmål", ",", "\u00a0"}, {"fi", "Finnish", "suomi", ",", "\u00a0"}, {"pl", "Polish", "polski", ",", "\u00a0"},
	{"cs", "Czech", "čeština", ",", "\u00a0"}, {"hu", "Hungarian", "magyar", ",", "\u00a0"}, {"ro", "Romanian", "română", ",", "."}, {"tr", "Turkish", "Türkçe", ",", "."},
	{"el", "Greek", "Ελληνικά", ",", "."}, {"ru", "Russian", "русский", ",", "\u00a0"}, {"uk", "Ukrainian", "українська", ",", "\u00a0"}, {"ja", "Japanese", "日本語", ".", ","},
	{"ko", "Korean", "한국어", ".", ","}, {"zh", "Chinese", "中文", ".", ","}, {"ar", "Arabic", "العربية", ".", ","}, {"he", "Hebrew", "עברית", ".", ","},
	{"hi", "Hindi", "हिन्दी", ".", ","}, {"th", "Thai", "ไทย", ".", ","}, {"vi", "Vietnamese", "Tiếng Việt", ",", "."}, {"id", "Indonesian", "Indonesia", ",", "."},
};
struct country { const char *code, *name, *currency; };
static const struct country countries[] = {
	{"US", "United States", "USD"}, {"GB", "United Kingdom", "GBP"}, {"CA", "Canada", "CAD"}, {"AU", "Australia", "AUD"}, {"NZ", "New Zealand", "NZD"}, {"IE", "Ireland", "EUR"},
	{"DE", "Germany", "EUR"}, {"AT", "Austria", "EUR"}, {"CH", "Switzerland", "CHF"}, {"FR", "France", "EUR"}, {"BE", "Belgium", "EUR"}, {"ES", "Spain", "EUR"}, {"MX", "Mexico", "MXN"},
	{"IT", "Italy", "EUR"}, {"PT", "Portugal", "EUR"}, {"BR", "Brazil", "BRL"}, {"NL", "Netherlands", "EUR"}, {"SE", "Sweden", "SEK"}, {"DK", "Denmark", "DKK"}, {"NO", "Norway", "NOK"},
	{"FI", "Finland", "EUR"}, {"PL", "Poland", "PLN"}, {"CZ", "Czechia", "CZK"}, {"HU", "Hungary", "HUF"}, {"RO", "Romania", "RON"}, {"TR", "Türkiye", "TRY"}, {"GR", "Greece", "EUR"},
	{"RU", "Russia", "RUB"}, {"UA", "Ukraine", "UAH"}, {"JP", "Japan", "JPY"}, {"KR", "South Korea", "KRW"}, {"CN", "China mainland", "CNY"}, {"TW", "Taiwan", "TWD"}, {"HK", "Hong Kong", "HKD"},
	{"IL", "Israel", "ILS"}, {"IN", "India", "INR"}, {"TH", "Thailand", "THB"}, {"VN", "Vietnam", "VND"}, {"ID", "Indonesia", "IDR"}, {"SA", "Saudi Arabia", "SAR"}, {"EG", "Egypt", "EGP"}, {"ZA", "South Africa", "ZAR"},
};
struct currency { const char *code, *symbol, *name; int digits; };
static const struct currency currencies[] = {
	{"USD", "$", "US Dollar", 2}, {"EUR", "€", "Euro", 2}, {"GBP", "£", "British Pound", 2}, {"JPY", "¥", "Japanese Yen", 0}, {"CNY", "¥", "Chinese Yuan", 2}, {"KRW", "₩", "South Korean Won", 0},
	{"CAD", "$", "Canadian Dollar", 2}, {"AUD", "$", "Australian Dollar", 2}, {"NZD", "$", "New Zealand Dollar", 2}, {"CHF", "CHF", "Swiss Franc", 2}, {"MXN", "$", "Mexican Peso", 2}, {"BRL", "R$", "Brazilian Real", 2},
	{"SEK", "kr", "Swedish Krona", 2}, {"DKK", "kr.", "Danish Krone", 2}, {"NOK", "kr", "Norwegian Krone", 2}, {"PLN", "zł", "Polish Zloty", 2}, {"CZK", "Kč", "Czech Koruna", 2}, {"HUF", "Ft", "Hungarian Forint", 2},
	{"RON", "RON", "Romanian Leu", 2}, {"TRY", "₺", "Turkish Lira", 2}, {"RUB", "₽", "Russian Ruble", 2}, {"UAH", "₴", "Ukrainian Hryvnia", 2}, {"TWD", "$", "New Taiwan Dollar", 2}, {"HKD", "HK$", "Hong Kong Dollar", 2},
	{"ILS", "₪", "Israeli New Shekel", 2}, {"INR", "₹", "Indian Rupee", 2}, {"THB", "฿", "Thai Baht", 2}, {"VND", "₫", "Vietnamese Dong", 0}, {"IDR", "Rp", "Indonesian Rupiah", 2}, {"SAR", "SAR", "Saudi Riyal", 2}, {"EGP", "EGP", "Egyptian Pound", 2}, {"ZAR", "R", "South African Rand", 2},
};
int strcmp(const char *, const char *);
#define FIND(name) static const struct name *find_##name(NSString *code, int first) { const char *c = code.UTF8String; int n = first == 'c' ? sizeof countries / sizeof *countries : first == 'l' ? sizeof languages / sizeof *languages : sizeof currencies / sizeof *currencies; const struct name *all = first == 'c' ? (void *)countries : first == 'l' ? (void *)languages : (void *)currencies; for (int i = 0; c && i < n; i++) if (!strcmp(*(const char **)&all[i], c)) return &all[i]; return NULL; }
FIND(language) FIND(country) FIND(currency)
#define TEXT(s) [NSString stringWithUTF8String:s]
@implementation NSLocale (IPLocales)
+ (instancetype)localeWithLocaleIdentifier:(NSString *)i { return [[self alloc] initWithLocaleIdentifier:i]; }
+ (NSArray *)availableLocaleIdentifiers { static NSArray *all; if (!all) all = @[@"en", @"en_US", @"en_GB", @"en_CA", @"en_AU", @"de", @"de_DE", @"fr", @"fr_FR", @"es", @"es_ES", @"es_MX", @"it", @"it_IT", @"pt", @"pt_BR", @"pt_PT", @"nl", @"nl_NL", @"sv", @"sv_SE", @"da", @"da_DK", @"nb", @"nb_NO", @"fi", @"fi_FI", @"pl", @"pl_PL", @"cs", @"cs_CZ", @"hu", @"hu_HU", @"ro", @"ro_RO", @"tr", @"tr_TR", @"el", @"el_GR", @"ru", @"ru_RU", @"uk", @"uk_UA", @"ja", @"ja_JP", @"ko", @"ko_KR", @"zh", @"zh_CN", @"zh_TW", @"ar", @"ar_SA", @"he", @"he_IL", @"hi", @"hi_IN", @"th", @"th_TH", @"vi", @"vi_VN", @"id", @"id_ID"]; return all; }
#define CODES(kind) NSMutableArray *a = [NSMutableArray array]; for (int i = 0; i < sizeof kind / sizeof *kind; i++) [a addObject:TEXT(kind[i].code)]; return a;
+ (NSArray *)ISOLanguageCodes { CODES(languages) } + (NSArray *)ISOCountryCodes { CODES(countries) } + (NSArray *)ISOCurrencyCodes { CODES(currencies) } + (NSArray *)commonISOCurrencyCodes { CODES(currencies) }
+ (NSUInteger)characterDirectionForLanguage:(NSString *)l { return [l hasPrefix:@"ar"] || [l hasPrefix:@"he"] || [l hasPrefix:@"fa"] || [l hasPrefix:@"ur"] ? 2 : 1; } + (NSUInteger)lineDirectionForLanguage:(NSString *)l { return 3; } + (NSString *)canonicalLanguageIdentifierFromString:(NSString *)s { return [s stringByReplacingOccurrencesOfString:@"_" withString:@"-"]; } + (NSString *)canonicalLocaleIdentifierFromString:(NSString *)s { return [s stringByReplacingOccurrencesOfString:@"-" withString:@"_"]; }
+ (NSDictionary *)componentsFromLocaleIdentifier:(NSString *)i { NSLocale *l = [self localeWithLocaleIdentifier:i]; NSMutableDictionary *d = [NSMutableDictionary dictionary]; if (l.languageCode) d[NSLocaleLanguageCode] = l.languageCode; if (l.countryCode) d[NSLocaleCountryCode] = l.countryCode; return d; }
+ (NSString *)localeIdentifierFromComponents:(NSDictionary *)d { NSString *l = d[NSLocaleLanguageCode] ?: @"en", *c = d[NSLocaleCountryCode]; return c ? [NSString stringWithFormat:@"%@_%@", l, c] : l; }
- (NSString *)languageCode { return [self objectForKey:NSLocaleLanguageCode]; } - (NSString *)countryCode { return [self objectForKey:NSLocaleCountryCode]; } - (NSString *)regionCode { return self.countryCode; } - (NSString *)languageIdentifier { return [self.localeIdentifier stringByReplacingOccurrencesOfString:@"_" withString:@"-"]; } - (NSString *)scriptCode { return nil; } - (NSString *)variantCode { return nil; } - (NSString *)calendarIdentifier { return @"gregorian"; } - (NSString *)collationIdentifier { return nil; } - (NSString *)collatorIdentifier { return self.localeIdentifier; }
- (const struct language *)_ip_language { return find_language(self.languageCode, 'l') ?: languages; } - (const struct currency *)_ip_currency { const struct country *c = find_country(self.countryCode, 'c'); return (c ? find_currency(TEXT(c->currency), 'm') : NULL) ?: currencies; }
- (NSString *)decimalSeparator { return [self.countryCode isEqual:@"CH"] || [self.countryCode isEqual:@"MX"] ? @"." : TEXT([self _ip_language]->decimal); } - (NSString *)groupingSeparator { return [self.countryCode isEqual:@"CH"] ? @"’" : [self.countryCode isEqual:@"MX"] ? @"," : TEXT([self _ip_language]->group); }
- (NSString *)currencyCode { return self.countryCode ? TEXT([self _ip_currency]->code) : nil; } - (NSString *)currencySymbol { return self.countryCode ? TEXT([self _ip_currency]->symbol) : @"¤"; } - (int)_ip_currencyDigits { return [self _ip_currency]->digits; }
- (BOOL)usesMetricSystem { return self.countryCode && ![self.countryCode isEqual:@"US"]; }
- (NSString *)quotationBeginDelimiter { return @"“"; } - (NSString *)quotationEndDelimiter { return @"”"; } - (NSString *)alternateQuotationBeginDelimiter { return @"‘"; } - (NSString *)alternateQuotationEndDelimiter { return @"’"; }
- (NSString *)localizedStringForLanguageCode:(NSString *)c { const struct language *l = find_language(c, 'l'); return !l ? c : [c isEqual:self.languageCode] ? TEXT(l->own) : TEXT(l->name); } - (NSString *)localizedStringForCountryCode:(NSString *)c { const struct country *x = find_country(c, 'c'); return x ? TEXT(x->name) : c.length ? c : nil; } - (NSString *)localizedStringForRegionCode:(NSString *)c { return [self localizedStringForCountryCode:c]; } - (NSString *)localizedStringForCurrencyCode:(NSString *)c { const struct currency *x = find_currency(c, 'm'); return x ? TEXT(x->name) : c.length ? c : nil; } - (NSString *)localizedStringForCalendarIdentifier:(NSString *)i { return [i isEqual:@"gregorian"] ? @"Gregorian Calendar" : i; }
- (NSString *)localizedStringForLocaleIdentifier:(NSString *)i { NSLocale *l = [NSLocale localeWithLocaleIdentifier:i]; NSString *a = [self localizedStringForLanguageCode:l.languageCode], *b = l.countryCode ? [self localizedStringForCountryCode:l.countryCode] : nil; return b ? [NSString stringWithFormat:@"%@ (%@)", a, b] : a; }
- (NSString *)displayNameForKey:(NSString *)k value:(id)v { return [k hasSuffix:@"LanguageCode"] || [k hasSuffix:@"LanguageCodeKey"] ? [self localizedStringForLanguageCode:v] : [k hasSuffix:@"CountryCode"] || [k hasSuffix:@"CountryCodeKey"] ? [self localizedStringForCountryCode:v] : [k hasSuffix:@"CurrencyCode"] || [k hasSuffix:@"CurrencySymbol"] ? [self localizedStringForCurrencyCode:v] : [k hasSuffix:@"Identifier"] || [k hasSuffix:@"IdentifierKey"] ? [self localizedStringForLocaleIdentifier:v] : nil; }
/// Everything that the emulator doesn't know. The key is without its prefix.
- (id)_ip_value:(NSString *)k {
	if ([k isEqual:@"DecimalSeparator"]) return self.decimalSeparator; if ([k isEqual:@"GroupingSeparator"]) return self.groupingSeparator; if ([k isEqual:@"CurrencySymbol"]) return self.currencySymbol; if ([k isEqual:@"CurrencyCode"]) return self.currencyCode;
	if ([k isEqual:@"UsesMetricSystem"]) return @(self.usesMetricSystem); if ([k isEqual:@"MeasurementSystem"]) return [self.countryCode isEqual:@"US"] ? @"U.S." : [self.countryCode isEqual:@"GB"] ? @"U.K." : @"Metric"; return nil;
}
- (BOOL)isEqual:(id)o { return o == self || ([o isKindOfClass:[NSLocale class]] && [self.localeIdentifier isEqual:[o localeIdentifier]]); } - (NSUInteger)hash { return self.localeIdentifier.hash; } - (NSString *)description { return self.localeIdentifier; }
@end
