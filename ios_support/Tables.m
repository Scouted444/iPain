/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
// Table and collection views.
#import "internal.h"
@interface UIScrollView (Host)
- (UIEdgeInsets)adjustedContentInset;
@end
/// Chevron, checkmark or info button at the right end of a cell.
@interface _IPAccessory : UIView { @public NSInteger _type; }
@end
@implementation _IPAccessory
- (void)drawRect:(CGRect)r {
    UIBezierPath *p = [UIBezierPath bezierPath]; CGFloat x = r.size.width / 2, y = r.size.height / 2; p.lineWidth = 2;
    if (_type == 3) { [[UIColor systemBlueColor] setStroke]; [p moveToPoint:CGPointMake(x - 6, y)]; [p addLineToPoint:CGPointMake(x - 2, y + 5)]; [p addLineToPoint:CGPointMake(x + 7, y - 6)]; }
    else if (_type == 4) { [[UIColor systemBlueColor] setStroke]; p = [UIBezierPath bezierPathWithOvalInRect:CGRectMake(x - 10, y - 10, 20, 20)]; p.lineWidth = 1.5; [p moveToPoint:CGPointMake(x, y - 2)]; [p addLineToPoint:CGPointMake(x, y + 6)]; [p moveToPoint:CGPointMake(x, y - 6)]; [p addLineToPoint:CGPointMake(x, y - 4.5)]; }
    else { [[UIColor colorWithRed:0.77 green:0.77 blue:0.78 alpha:1] setStroke]; [p moveToPoint:CGPointMake(x + 1, y - 6)]; [p addLineToPoint:CGPointMake(x + 7, y)]; [p addLineToPoint:CGPointMake(x + 1, y + 6)]; }
    [p stroke];
}
@end

@interface UITableViewCell () { @public UIView *_separator; _IPAccessory *_mark; NSInteger _style; CGFloat _inset; }
@end
@implementation UITableViewCell
@synthesize textLabel = _textLabel, detailTextLabel = _detailTextLabel, imageView = _imageView;
- (instancetype)initWithFrame:(CGRect)f { return [self initWithStyle:0 reuseIdentifier:nil]; }
- (instancetype)initWithStyle:(NSInteger)s reuseIdentifier:(NSString *)r { if ((self = [super initWithFrame:CGRectMake(0, 0, 320, 44)])) { _style = s; _reuseIdentifier = [r copy]; _selectionStyle = 3; self.backgroundColor = [UIColor whiteColor]; _contentView = [[UIView alloc] initWithFrame:CGRectMake(0, 0, 320, 44)]; [self addSubview:_contentView]; _separator = [UIView new]; _separator.backgroundColor = [UIColor colorWithRed:0.78 green:0.78 blue:0.8 alpha:1]; [self addSubview:_separator]; } return self; }
- (UILabel *)textLabel { if (!_textLabel) { _textLabel = [UILabel new]; _textLabel.font = [UIFont systemFontOfSize:17]; [_contentView addSubview:_textLabel]; [self setNeedsLayout]; } return _textLabel; }
- (UILabel *)detailTextLabel { if (!_detailTextLabel && _style) { _detailTextLabel = [UILabel new]; _detailTextLabel.font = [UIFont systemFontOfSize:_style == 3 ? 12 : 17]; if (_style != 3) _detailTextLabel.textColor = [UIColor systemGrayColor]; [_contentView addSubview:_detailTextLabel]; [self setNeedsLayout]; } return _detailTextLabel; }
- (UIImageView *)imageView { if (!_imageView) { _imageView = [[UIImageView alloc] initWithImage:nil]; [_contentView addSubview:_imageView]; [self setNeedsLayout]; } return _imageView; }
- (void)setAccessoryType:(NSInteger)t { _accessoryType = t; if (!_mark && t) { _mark = [_IPAccessory new]; _mark.backgroundColor = [UIColor clearColor]; _mark.opaque = NO; _mark.userInteractionEnabled = NO; [self addSubview:_mark]; } _mark.hidden = !t; if (_mark) _mark->_type = t; [_mark setNeedsDisplay]; [self setNeedsLayout]; }
- (void)setAccessoryView:(UIView *)v { [_accessoryView removeFromSuperview]; _accessoryView = v; if (v) [self addSubview:v]; [self setNeedsLayout]; }
- (void)setBackgroundView:(UIView *)v { [_backgroundView removeFromSuperview]; _backgroundView = v; if (v) [self insertSubview:v atIndex:0]; [self setNeedsLayout]; }
- (void)_color { self.backgroundColor = (_highlighted || _selected) && _selectionStyle ? [UIColor colorWithRed:0.82 green:0.82 blue:0.84 alpha:1] : objc_getAssociatedObject(self, @selector(_color)) ?: [UIColor whiteColor]; }
- (void)setHighlighted:(BOOL)h { [self setHighlighted:h animated:NO]; } - (void)setHighlighted:(BOOL)h animated:(BOOL)a { if (h == _highlighted) return; if (h && !_selected) objc_setAssociatedObject(self, @selector(_color), self.backgroundColor, 1); _highlighted = h; [self _color]; }
- (void)setSelected:(BOOL)s { [self setSelected:s animated:NO]; } - (void)setSelected:(BOOL)s animated:(BOOL)a { if (s == _selected) return; if (s && !_highlighted) objc_setAssociatedObject(self, @selector(_color), self.backgroundColor, 1); _selected = s; if (a) [UIView animateWithDuration:0.3 animations:^{ [self _color]; }]; else [self _color]; }
- (void)prepareForReuse {} - (void)setEditing:(BOOL)e {} - (void)setSeparatorInset:(UIEdgeInsets)i { _inset = i.left; } - (BOOL)showsReorderControl { return NO; } - (void)setShowsReorderControl:(BOOL)b {}
- (void)layoutSubviews {
    CGSize s = self.bounds.size; CGFloat right = s.width; _backgroundView.frame = CGRectMake(0, 0, s.width, s.height);
    if (_accessoryView) { CGSize a = _accessoryView.bounds.size; _accessoryView.frame = CGRectMake(s.width - a.width - 16, (s.height - a.height) / 2, a.width, a.height); right = s.width - a.width - 16; } else if (_accessoryType) { _mark.frame = CGRectMake(s.width - 36, 0, 26, s.height); right = s.width - 36; }
    CGRect f = CGRectMake(0, 0, right, s.height); if (!IPRectEqual(_contentView.frame, f)) _contentView.frame = f; CGFloat x = 16;
    if (_imageView.image) { CGSize i = _imageView.image.size; CGFloat k = MIN(1, (s.height - 4) / MAX(i.height, 1)); _imageView.frame = CGRectMake(x, (s.height - i.height * k) / 2, i.width * k, i.height * k); x += i.width * k + 16; }
    CGFloat w = right - x - (right == s.width ? 16 : 4); CGSize t = _textLabel ? [_textLabel sizeThatFits:CGSizeMake(w, 0)] : CGSizeMake(0, 0), d = _detailTextLabel ? [_detailTextLabel sizeThatFits:CGSizeMake(w, 0)] : CGSizeMake(0, 0);
    if (_style == 3 && _detailTextLabel.text.length) { CGFloat y = (s.height - t.height - d.height) / 2; _textLabel.frame = CGRectMake(x, y, w, t.height); _detailTextLabel.frame = CGRectMake(x, y + t.height, w, d.height); }
    else if (_detailTextLabel) { CGFloat dw = MIN(d.width, w); _detailTextLabel.frame = CGRectMake(x + w - dw, 0, dw, s.height); _textLabel.frame = CGRectMake(x, 0, MAX(0, w - dw - 8), s.height); } else _textLabel.frame = CGRectMake(x, 0, w, s.height);
    CGFloat i = _inset ?: x; _separator.frame = CGRectMake(i, s.height - 0.5, s.width - i, 0.5);
}
- (CGSize)_ip_fit:(CGFloat)w { return [_contentView.constraints count] ? [_contentView systemLayoutSizeFittingSize:CGSizeMake(w - (_accessoryView || _accessoryType ? 36 : 0), 0)] : CGSizeMake(w, _textLabel && _textLabel.numberOfLines != 1 ? MAX(44, [_textLabel sizeThatFits:CGSizeMake(w - 32, 0)].height + 22) : _style == 3 ? 58 : 44); }
@end
@interface UITableViewHeaderFooterView : UIView
@property(nonatomic, readonly) UILabel *textLabel; @property(nonatomic, readonly) UIView *contentView; @property(nonatomic, copy) NSString *reuseIdentifier;
@end
@implementation UITableViewHeaderFooterView
- (instancetype)initWithReuseIdentifier:(NSString *)r { if ((self = [super initWithFrame:CGRectMake(0, 0, 320, 28)])) { _reuseIdentifier = [r copy]; self.backgroundColor = [UIColor colorWithRed:0.95 green:0.95 blue:0.97 alpha:1]; _contentView = [UIView new]; [self addSubview:_contentView]; _textLabel = [UILabel new]; _textLabel.font = [UIFont boldSystemFontOfSize:16]; [_contentView addSubview:_textLabel]; } return self; }
- (instancetype)initWithFrame:(CGRect)f { return [self initWithReuseIdentifier:nil]; }
- (void)layoutSubviews { CGSize s = self.bounds.size; _contentView.frame = CGRectMake(0, 0, s.width, s.height); _textLabel.frame = CGRectMake(16, 0, s.width - 32, s.height); }
@end

@protocol _IPTableDelegate
- (CGFloat)tableView:(id)t heightForRowAtIndexPath:(id)p; - (CGFloat)tableView:(id)t heightForHeaderInSection:(NSInteger)s; - (CGFloat)tableView:(id)t heightForFooterInSection:(NSInteger)s; - (NSInteger)numberOfSectionsInTableView:(id)t; - (NSInteger)tableView:(id)t numberOfRowsInSection:(NSInteger)s; - (UITableViewCell *)tableView:(id)t cellForRowAtIndexPath:(id)p; - (NSString *)tableView:(id)t titleForHeaderInSection:(NSInteger)s; - (NSString *)tableView:(id)t titleForFooterInSection:(NSInteger)s; - (UIView *)tableView:(id)t viewForHeaderInSection:(NSInteger)s; - (UIView *)tableView:(id)t viewForFooterInSection:(NSInteger)s; - (void)tableView:(id)t didSelectRowAtIndexPath:(id)p; - (void)tableView:(id)t didDeselectRowAtIndexPath:(id)p; - (id)tableView:(id)t willSelectRowAtIndexPath:(id)p; - (void)tableView:(id)t willDisplayCell:(id)c forRowAtIndexPath:(id)p; - (void)tableView:(id)t commitEditingStyle:(NSInteger)s forRowAtIndexPath:(id)p;
- (NSInteger)numberOfSectionsInCollectionView:(id)c; - (NSInteger)collectionView:(id)c numberOfItemsInSection:(NSInteger)s; - (id)collectionView:(id)c cellForItemAtIndexPath:(id)p; - (void)collectionView:(id)c didSelectItemAtIndexPath:(id)p; - (CGSize)collectionView:(id)c layout:(id)l sizeForItemAtIndexPath:(id)p; - (UIEdgeInsets)collectionView:(id)c layout:(id)l insetForSectionAtIndex:(NSInteger)s; - (CGFloat)collectionView:(id)c layout:(id)l minimumLineSpacingForSectionAtIndex:(NSInteger)s; - (CGFloat)collectionView:(id)c layout:(id)l minimumInteritemSpacingForSectionAtIndex:(NSInteger)s;
@end
#define HAS(o, s) [(id)(o) respondsToSelector:@selector(s)]

struct Row { CGFloat y, height; int section, row; }; // row -1: header, -2: footer
@implementation UITableView {
    struct Row *_rows; int _count, _capacity; NSMutableDictionary *_visible, *_pool, *_classes; NSIndexPath *_selected; BOOL _loaded; CGFloat _width; CGPoint _down; NSIndexPath *_pressed; int _updates;
}
- (instancetype)initWithFrame:(CGRect)f style:(NSInteger)s { if ((self = [super initWithFrame:f])) { _style = s; _rowHeight = -1; _sectionHeaderHeight = _sectionFooterHeight = -1; _separatorStyle = 1; _allowsSelection = YES; _visible = [NSMutableDictionary new]; _pool = [NSMutableDictionary new]; _classes = [NSMutableDictionary new]; self.backgroundColor = s ? [UIColor colorWithRed:0.95 green:0.95 blue:0.97 alpha:1] : [UIColor whiteColor]; self.clipsToBounds = YES; } return self; }
- (instancetype)initWithFrame:(CGRect)f { return [self initWithFrame:f style:0]; }
- (void)dealloc { free(_rows); }
- (id)_source { return _dataSource; } - (id)_target { return self.delegate; }
- (void)setDataSource:(id)d { _dataSource = d; _loaded = NO; [self setNeedsLayout]; }
- (void)registerClass:(Class)c forCellReuseIdentifier:(NSString *)r { _classes[r] = (id)c; } - (void)registerClass:(Class)c forHeaderFooterViewReuseIdentifier:(NSString *)r { _classes[[@"h:" stringByAppendingString:r]] = (id)c; } - (void)registerNib:(id)n forCellReuseIdentifier:(NSString *)r { _classes[r] = n; }
- (id)dequeueReusableCellWithIdentifier:(NSString *)r { NSMutableArray *a = _pool[r ?: @""]; UITableViewCell *c = a.lastObject; if (c) { [a removeLastObject]; c.highlighted = NO; [c setSelected:NO animated:NO]; [c prepareForReuse]; return c; } id k = _classes[r ?: @""]; if (!k) return nil; if ([k respondsToSelector:@selector(instantiateWithOwner:options:)]) { for (id o in [k performSelector:@selector(instantiateWithOwner:options:) withObject:nil withObject:nil]) if ([o isKindOfClass:[UITableViewCell class]]) return o; return nil; } return [(UITableViewCell *)[(Class)k alloc] initWithStyle:0 reuseIdentifier:r]; }
- (NSArray *)instantiateWithOwner:(id)o options:(id)p { return nil; }
- (id)dequeueReusableCellWithIdentifier:(NSString *)r forIndexPath:(NSIndexPath *)p { return [self dequeueReusableCellWithIdentifier:r]; }
- (id)dequeueReusableHeaderFooterViewWithIdentifier:(NSString *)r { Class k = (Class)_classes[[@"h:" stringByAppendingString:r]]; return k ? [(UITableViewHeaderFooterView *)[k alloc] initWithReuseIdentifier:r] : nil; }
- (void)_add:(CGFloat *)y height:(CGFloat)h section:(int)s row:(int)r { if (_count == _capacity) { _capacity = _capacity * 2 + 64; _rows = realloc(_rows, _capacity * sizeof *_rows); } _rows[_count++] = (struct Row){*y, h, s, r}; *y += h; }
- (void)_measure {
    _loaded = YES; _count = 0; _width = self.bounds.size.width; id d = [self _source], t = [self _target]; CGFloat y = 0; if (_tableHeaderView) { CGSize s = _tableHeaderView.bounds.size; _tableHeaderView.frame = CGRectMake(0, 0, _width, s.height); y = s.height; }
    NSInteger sections = !d ? 0 : HAS(d, numberOfSectionsInTableView:) ? [d numberOfSectionsInTableView:self] : 1;
    for (int s = 0; s < sections; s++) {
        BOOL titled = HAS(d, tableView:titleForHeaderInSection:) && [d tableView:self titleForHeaderInSection:s], own = HAS(t, tableView:viewForHeaderInSection:); CGFloat h = HAS(t, tableView:heightForHeaderInSection:) ? [t tableView:self heightForHeaderInSection:s] : titled || own ? (_sectionHeaderHeight >= 0 ? _sectionHeaderHeight : _style ? 38 : 28) : _style ? 20 : 0; if (h < 0) h = titled || own ? 28 : 0; if (h > 0) [self _add:&y height:h section:s row:-1];
        NSInteger n = [d tableView:self numberOfRowsInSection:s];
        for (int r = 0; r < n; r++) { CGFloat rh = HAS(t, tableView:heightForRowAtIndexPath:) ? [t tableView:self heightForRowAtIndexPath:[NSIndexPath indexPathForRow:r inSection:s]] : _rowHeight; if (rh < 0) { NSIndexPath *p = [NSIndexPath indexPathForRow:r inSection:s]; UITableViewCell *c = _visible[p]; BOOL mine = c == nil; if (mine) c = [d tableView:self cellForRowAtIndexPath:p]; rh = [c _ip_fit:_width].height; if (mine) [self _recycle:c]; } [self _add:&y height:MAX(rh, 0) section:s row:r]; }
        BOOL foot = HAS(d, tableView:titleForFooterInSection:) && [d tableView:self titleForFooterInSection:s]; h = HAS(t, tableView:heightForFooterInSection:) ? [t tableView:self heightForFooterInSection:s] : foot ? 28 : HAS(t, tableView:viewForFooterInSection:) ? MAX(_sectionFooterHeight, 0) : _style ? 16 : 0; if (h > 0) [self _add:&y height:h section:s row:-2];
    }
    if (_tableFooterView) { CGSize s = _tableFooterView.bounds.size; _tableFooterView.frame = CGRectMake(0, y, _width, s.height); y += s.height; }
    CGSize z = CGSizeMake(_width, y); CGSize old = self.contentSize; if (old.width != z.width || old.height != z.height) self.contentSize = z;
}
- (void)_recycle:(UIView *)v { [v removeFromSuperview]; if (![v isKindOfClass:[UITableViewCell class]]) return; NSString *r = [(UITableViewCell *)v reuseIdentifier]; if (!r) return; NSMutableArray *a = _pool[r]; if (!a) _pool[r] = a = [NSMutableArray array]; if (a.count < 20) [a addObject:v]; }
static NSIndexPath *key(struct Row *r) { return [NSIndexPath indexPathForRow:r->row inSection:r->section]; }
- (UIView *)_make:(struct Row *)r {
    id d = [self _source], t = [self _target]; if (r->row >= 0) { NSIndexPath *p = key(r); UITableViewCell *c = [d tableView:self cellForRowAtIndexPath:p]; c->_separator.hidden = !_separatorStyle; if (_separatorColor) c->_separator.backgroundColor = _separatorColor; [c setSelected:_selected && [_selected isEqual:p] animated:NO]; if (HAS(t, tableView:willDisplayCell:forRowAtIndexPath:)) [t tableView:self willDisplayCell:c forRowAtIndexPath:p]; return c; }
    BOOL head = r->row == -1; UIView *v = head ? (HAS(t, tableView:viewForHeaderInSection:) ? [t tableView:self viewForHeaderInSection:r->section] : nil) : HAS(t, tableView:viewForFooterInSection:) ? [t tableView:self viewForFooterInSection:r->section] : nil; if (v) return v; NSString *s = head ? (HAS(d, tableView:titleForHeaderInSection:) ? [d tableView:self titleForHeaderInSection:r->section] : nil) : HAS(d, tableView:titleForFooterInSection:) ? [d tableView:self titleForFooterInSection:r->section] : nil; if (!s) return nil;
    UITableViewHeaderFooterView *f = [[UITableViewHeaderFooterView alloc] initWithReuseIdentifier:nil]; f.textLabel.text = _style && head ? [s uppercaseString] : s; if (_style || !head) { f.textLabel.font = [UIFont systemFontOfSize:13]; f.textLabel.textColor = [UIColor systemGrayColor]; } if (_style) f.backgroundColor = [UIColor clearColor]; return f;
}
- (void)layoutSubviews {
    [super layoutSubviews]; if (_updates) return; CGRect b = self.bounds; if (!_loaded || b.size.width != _width) { for (id k in [_visible allKeys]) [self _recycle:_visible[k]]; [_visible removeAllObjects]; [self _measure]; b = self.bounds; }
    CGFloat inset = self.adjustedContentInset.top, top = b.origin.y, bottom = top + b.size.height, sticky = top + inset; int lo = 0, hi = _count; while (lo < hi) { int m = (lo + hi) / 2; if (_rows[m].y + _rows[m].height <= top) lo = m + 1; else hi = m; }
    NSMutableDictionary *keep = [NSMutableDictionary dictionary]; int end = lo; for (; end < _count && _rows[end].y < bottom; end++) { NSIndexPath *k = key(&_rows[end]); UIView *v = _visible[k]; if (v) keep[k] = v; }
    for (NSIndexPath *k in [_visible allKeys]) if (!keep[k]) [self _recycle:_visible[k]];
    for (int i = lo; i < end; i++) { struct Row r = _rows[i]; NSIndexPath *k = key(&r); UIView *v = keep[k]; if (!v) { v = [self _make:&r]; if (!v) continue; keep[k] = v; } if (v.superview != self) [self insertSubview:v atIndex:0]; CGRect f = CGRectMake(0, r.y, _width, r.height); if (r.row == -1 && !_style) { CGFloat stop = r.y; for (int j = i + 1; j < _count && _rows[j].section == r.section; j++) stop = _rows[j].y + _rows[j].height; f.origin.y = MAX(r.y, MIN(sticky, stop - r.height)); } if (!IPRectEqual(v.frame, f)) v.frame = f; }
    // Section headers stick to the top.
    if (!_style && lo < _count && _rows[lo].row >= 0) for (int i = lo; i >= 0; i--) if (_rows[i].row == -1) { struct Row r = _rows[i]; if (r.section != _rows[lo].section) break; NSIndexPath *k = key(&r); UIView *v = keep[k] ?: _visible[k] ?: [self _make:&r]; if (!v) break; keep[k] = v; CGFloat stop = r.y; for (int j = i + 1; j < _count && _rows[j].section == r.section; j++) stop = _rows[j].y + _rows[j].height; v.frame = CGRectMake(0, MAX(r.y, MIN(sticky, stop - r.height)), _width, r.height); [self addSubview:v]; break; }
    _visible = keep;
}
- (void)reloadData { _loaded = NO; _selected = nil; [self setNeedsLayout]; }
- (void)_reloadKeeping { if (_updates) return; _loaded = NO; [self setNeedsLayout]; }
- (void)insertRowsAtIndexPaths:(NSArray *)a withRowAnimation:(NSInteger)n { [self _reloadKeeping]; } - (void)deleteRowsAtIndexPaths:(NSArray *)a withRowAnimation:(NSInteger)n { [self _reloadKeeping]; } - (void)reloadRowsAtIndexPaths:(NSArray *)a withRowAnimation:(NSInteger)n { [self _reloadKeeping]; } - (void)insertSections:(id)s withRowAnimation:(NSInteger)n { [self _reloadKeeping]; } - (void)deleteSections:(id)s withRowAnimation:(NSInteger)n { [self _reloadKeeping]; } - (void)reloadSections:(id)s withRowAnimation:(NSInteger)n { [self _reloadKeeping]; } - (void)moveRowAtIndexPath:(id)a toIndexPath:(id)b { [self _reloadKeeping]; }
- (void)beginUpdates { _updates++; } - (void)endUpdates { if (_updates) _updates--; [self _reloadKeeping]; } - (void)performBatchUpdates:(void (^)(void))u completion:(void (^)(BOOL))c { [self beginUpdates]; if (u) u(); [self endUpdates]; if (c) c(YES); }
- (void)setTableHeaderView:(UIView *)v { [_tableHeaderView removeFromSuperview]; _tableHeaderView = v; if (v) [self addSubview:v]; [self _reloadKeeping]; } - (void)setTableFooterView:(UIView *)v { [_tableFooterView removeFromSuperview]; _tableFooterView = v; if (v) [self addSubview:v]; [self _reloadKeeping]; } - (void)setRowHeight:(CGFloat)h { _rowHeight = h; [self _reloadKeeping]; } - (void)setSeparatorStyle:(NSInteger)s { _separatorStyle = s; [self _reloadKeeping]; }
- (NSInteger)numberOfSections { [self _ensure]; return _count ? _rows[_count - 1].section + 1 : 0; } - (NSInteger)numberOfRowsInSection:(NSInteger)s { return [[self _source] tableView:self numberOfRowsInSection:s]; }
- (void)_ensure { if (!_loaded) [self _measure]; }
- (UITableViewCell *)cellForRowAtIndexPath:(NSIndexPath *)p { id c = _visible[p]; return p.row >= 0 ? c : nil; } - (NSIndexPath *)indexPathForCell:(UITableViewCell *)c { for (NSIndexPath *k in [_visible allKeys]) if (_visible[k] == c) return k; return nil; }
- (NSArray *)indexPathsForVisibleRows { NSMutableArray *a = [NSMutableArray array]; for (NSIndexPath *k in [_visible allKeys]) if (k.row >= 0) [a addObject:k]; return [a sortedArrayUsingComparator:^NSInteger(id x, id y) { return [x compare:y]; }]; } - (NSArray *)visibleCells { NSMutableArray *a = [NSMutableArray array]; for (id k in self.indexPathsForVisibleRows) [a addObject:_visible[k]]; return a; }
- (NSIndexPath *)indexPathForRowAtPoint:(CGPoint)p { [self _ensure]; for (int i = 0; i < _count; i++) if (_rows[i].row >= 0 && p.y >= _rows[i].y && p.y < _rows[i].y + _rows[i].height) return key(&_rows[i]); return nil; }
- (CGRect)rectForRowAtIndexPath:(NSIndexPath *)p { [self _ensure]; for (int i = 0; i < _count; i++) if (_rows[i].row == p.row && _rows[i].section == p.section) return CGRectMake(0, _rows[i].y, _width, _rows[i].height); return CGRectMake(0, 0, 0, 0); }
- (NSIndexPath *)indexPathForSelectedRow { return _selected; } - (NSArray *)indexPathsForSelectedRows { return _selected ? @[_selected] : nil; }
- (void)selectRowAtIndexPath:(NSIndexPath *)p animated:(BOOL)a scrollPosition:(NSInteger)s { if (_selected) [self deselectRowAtIndexPath:_selected animated:a]; _selected = p; [[self cellForRowAtIndexPath:p] setSelected:YES animated:NO]; if (s) [self scrollToRowAtIndexPath:p atScrollPosition:s animated:a]; }
- (void)deselectRowAtIndexPath:(NSIndexPath *)p animated:(BOOL)a { [[self cellForRowAtIndexPath:p] setSelected:NO animated:a]; if ([_selected isEqual:p]) _selected = nil; }
- (void)scrollToRowAtIndexPath:(NSIndexPath *)p atScrollPosition:(NSInteger)s animated:(BOOL)a { CGRect r = [self rectForRowAtIndexPath:p]; UIEdgeInsets in_ = self.adjustedContentInset; CGFloat h = self.bounds.size.height - in_.top - in_.bottom, y = self.contentOffset.y + in_.top, top = 0; if (s == 1) y = r.origin.y; else if (s == 2) y = r.origin.y + r.size.height / 2 - h / 2; else if (s == 3) y = r.origin.y + r.size.height - h; else if (r.origin.y < y) y = r.origin.y; else if (r.origin.y + r.size.height > y + h) y = r.origin.y + r.size.height - h; [self setContentOffset:CGPointMake(0, MAX(top, MIN(y, MAX(0, self.contentSize.height - h))) - in_.top) animated:a]; }
// Touches that nothing inside the cell wants end up here.
- (void)touchesBegan:(id)t withEvent:(id)e { [super touchesBegan:t withEvent:e]; CGPoint p = [(UITouch *)[(NSSet *)t anyObject] locationInView:self]; _down = [(UITouch *)[(NSSet *)t anyObject] locationInView:nil]; _pressed = _allowsSelection ? [self indexPathForRowAtPoint:p] : nil; NSIndexPath *k = _pressed; if (k) dispatch_after(dispatch_time(0, 80000000), MAINQ, ^{ if (self->_pressed == k) [self cellForRowAtIndexPath:k].highlighted = YES; }); }
- (void)touchesMoved:(id)t withEvent:(id)e { [super touchesMoved:t withEvent:e]; CGPoint p = [(UITouch *)[(NSSet *)t anyObject] locationInView:nil]; if (_pressed && (fabs(p.x - _down.x) > 10 || fabs(p.y - _down.y) > 10)) { [self cellForRowAtIndexPath:_pressed].highlighted = NO; _pressed = nil; } }
- (void)touchesCancelled:(id)t withEvent:(id)e { [super touchesCancelled:t withEvent:e]; [self cellForRowAtIndexPath:_pressed].highlighted = NO; _pressed = nil; }
- (void)touchesEnded:(id)t withEvent:(id)e {
    [super touchesEnded:t withEvent:e]; NSIndexPath *p = _pressed; _pressed = nil; if (!p) return; [self cellForRowAtIndexPath:p].highlighted = NO; id d = [self _target]; if (HAS(d, tableView:willSelectRowAtIndexPath:)) p = [d tableView:self willSelectRowAtIndexPath:p]; if (!p) return;
    NSIndexPath *old = _selected; if (old && ![old isEqual:p]) { [self deselectRowAtIndexPath:old animated:YES]; if (HAS(d, tableView:didDeselectRowAtIndexPath:)) [d tableView:self didDeselectRowAtIndexPath:old]; } _selected = p; [[self cellForRowAtIndexPath:p] setSelected:YES animated:NO]; if (HAS(d, tableView:didSelectRowAtIndexPath:)) [d tableView:self didSelectRowAtIndexPath:p];
}
- (void)setEditing:(BOOL)e animated:(BOOL)a { _editing = e; } - (void)setAllowsMultipleSelection:(BOOL)b {} - (void)setAllowsSelectionDuringEditing:(BOOL)b {} - (void)setSeparatorInset:(UIEdgeInsets)i {} - (void)setCellLayoutMarginsFollowReadableWidth:(BOOL)b {} - (void)setSectionHeaderTopPadding:(CGFloat)p {} - (void)setEstimatedSectionHeaderHeight:(CGFloat)h {} - (void)setEstimatedSectionFooterHeight:(CGFloat)h {} - (void)setPrefetchDataSource:(id)d {} - (void)setRefreshControl:(id)c {} - (void)setSectionIndexColor:(id)c {}
@end
@implementation UITableViewController { UITableView *_table; NSInteger _style; }
- (instancetype)initWithStyle:(NSInteger)s { if ((self = [self initWithNibName:nil bundle:nil])) _style = s; return self; }
- (void)loadView { _table = [[UITableView alloc] initWithFrame:[UIScreen mainScreen].bounds style:_style]; _table.dataSource = self; _table.delegate = self; self.view = _table; }
- (UITableView *)tableView { return (UITableView *)self.view; } - (void)setTableView:(UITableView *)t { self.view = t; } - (void)setClearsSelectionOnViewWillAppear:(BOOL)b {} - (void)setRefreshControl:(id)c {}
@end

// === Collections ===
@interface UICollectionReusableView : UIView
@property(nonatomic, copy) NSString *reuseIdentifier;
@end
@implementation UICollectionReusableView
- (void)prepareForReuse {}
@end
@interface UICollectionViewCell : UICollectionReusableView
@property(nonatomic, readonly) UIView *contentView; @property(nonatomic) BOOL selected, highlighted; @property(nonatomic, retain) UIView *backgroundView, *selectedBackgroundView;
@end
@implementation UICollectionViewCell
- (instancetype)initWithFrame:(CGRect)f { if ((self = [super initWithFrame:f])) { _contentView = [[UIView alloc] initWithFrame:CGRectMake(0, 0, f.size.width, f.size.height)]; _contentView.autoresizingMask = 18; [self addSubview:_contentView]; } return self; }
@end
@interface UICollectionViewLayout : NSObject
@property(nonatomic, weak) UIView *collectionView;
- (void)invalidateLayout;
@end
@implementation UICollectionViewLayout
- (void)invalidateLayout { [(id)_collectionView performSelector:@selector(_ip_invalidate)]; }
@end
@interface UICollectionViewFlowLayout : UICollectionViewLayout
@property(nonatomic) CGSize itemSize, estimatedItemSize, headerReferenceSize, footerReferenceSize; @property(nonatomic) CGFloat minimumLineSpacing, minimumInteritemSpacing; @property(nonatomic) UIEdgeInsets sectionInset; @property(nonatomic) NSInteger scrollDirection;
@end
@implementation UICollectionViewFlowLayout
- (instancetype)init { if ((self = [super init])) { _itemSize = CGSizeMake(50, 50); _minimumLineSpacing = _minimumInteritemSpacing = 10; } return self; }
@end
@interface UICollectionView : UIScrollView
@property(nonatomic, weak) id dataSource; @property(nonatomic, retain) UICollectionViewFlowLayout *collectionViewLayout; @property(nonatomic, retain) UIView *backgroundView;
@end
struct Item { CGRect frame; int section, item; };
@implementation UICollectionView { struct Item *_items; int _count, _capacity; NSMutableDictionary *_visible, *_pool, *_classes; BOOL _loaded; CGSize _size; CGPoint _down; NSIndexPath *_pressed; }
- (instancetype)initWithFrame:(CGRect)f collectionViewLayout:(UICollectionViewFlowLayout *)l { if ((self = [super initWithFrame:f])) { _collectionViewLayout = l; l.collectionView = self; _visible = [NSMutableDictionary new]; _pool = [NSMutableDictionary new]; _classes = [NSMutableDictionary new]; self.clipsToBounds = YES; if (![l isKindOfClass:[UICollectionViewFlowLayout class]]) NSLog(@"[missing] collection view layout %@", [l class]); } return self; }
- (instancetype)initWithFrame:(CGRect)f { return [self initWithFrame:f collectionViewLayout:[UICollectionViewFlowLayout new]]; }
- (void)dealloc { free(_items); } - (void)_ip_invalidate { _loaded = NO; [self setNeedsLayout]; } - (void)reloadData { [self _ip_invalidate]; } - (void)setDataSource:(id)d { _dataSource = d; [self _ip_invalidate]; }
- (void)registerClass:(Class)c forCellWithReuseIdentifier:(NSString *)r { _classes[r] = (id)c; }
- (id)dequeueReusableCellWithReuseIdentifier:(NSString *)r forIndexPath:(NSIndexPath *)p { NSMutableArray *a = _pool[r]; UICollectionViewCell *c = a.lastObject; if (c) { [a removeLastObject]; [c prepareForReuse]; return c; } c = [[(Class)_classes[r] alloc] initWithFrame:CGRectMake(0, 0, 50, 50)]; c.reuseIdentifier = r; return c; }
- (void)_measure {
    _loaded = YES; _count = 0; _size = self.bounds.size; id d = _dataSource, t = self.delegate; UICollectionViewFlowLayout *l = _collectionViewLayout; BOOL across = l.scrollDirection == 1; if (![l isKindOfClass:[UICollectionViewFlowLayout class]]) return; CGFloat limit = across ? _size.height : _size.width, pos = 0; NSInteger sections = !d ? 0 : HAS(d, numberOfSectionsInCollectionView:) ? [d numberOfSectionsInCollectionView:self] : 1;
    for (int s = 0; s < sections; s++) {
        UIEdgeInsets in_ = HAS(t, collectionView:layout:insetForSectionAtIndex:) ? [t collectionView:self layout:l insetForSectionAtIndex:s] : l.sectionInset; CGFloat gap = HAS(t, collectionView:layout:minimumLineSpacingForSectionAtIndex:) ? [t collectionView:self layout:l minimumLineSpacingForSectionAtIndex:s] : l.minimumLineSpacing, between = HAS(t, collectionView:layout:minimumInteritemSpacingForSectionAtIndex:) ? [t collectionView:self layout:l minimumInteritemSpacingForSectionAtIndex:s] : l.minimumInteritemSpacing;
        CGFloat start = across ? in_.top : in_.left, end = limit - (across ? in_.bottom : in_.right), x = start, thick = 0; pos += across ? in_.left : in_.top; int first = _count; NSInteger n = [d collectionView:self numberOfItemsInSection:s];
        for (int i = 0; i <= n; i++) {
            CGSize z = {0, 0}; if (i < n) z = HAS(t, collectionView:layout:sizeForItemAtIndexPath:) ? [t collectionView:self layout:l sizeForItemAtIndexPath:[NSIndexPath indexPathForRow:i inSection:s]] : l.itemSize; CGFloat len = across ? z.height : z.width, th = across ? z.width : z.height;
            if (i == n || (x > start && x + len > end + 0.01)) { int k = _count - first; if (k > 1 && (i < n)) { CGFloat used = 0; for (int j = first; j < _count; j++) used += across ? _items[j].frame.size.height : _items[j].frame.size.width; CGFloat g = (end - start - used) / (k - 1), q = start; for (int j = first; j < _count; j++) { if (across) { _items[j].frame.origin.y = q; q += _items[j].frame.size.height + g; } else { _items[j].frame.origin.x = q; q += _items[j].frame.size.width + g; } } } for (int j = first; j < _count; j++) { CGRect *f = &_items[j].frame; if (across) f->origin.x = pos + (thick - f->size.width) / 2; else f->origin.y = pos + (thick - f->size.height) / 2; } pos += thick + (i < n ? gap : 0); first = _count; x = start; thick = 0; }
            if (i == n) break; if (_count == _capacity) { _capacity = _capacity * 2 + 64; _items = realloc(_items, _capacity * sizeof *_items); } _items[_count++] = (struct Item){across ? CGRectMake(0, x, z.width, z.height) : CGRectMake(x, 0, z.width, z.height), s, i}; x += len + between; thick = MAX(thick, th);
        }
        pos += across ? in_.right : in_.bottom;
    }
    self.contentSize = across ? CGSizeMake(pos, _size.height) : CGSizeMake(_size.width, pos);
}
- (void)_recycle:(UICollectionViewCell *)c { [c removeFromSuperview]; NSString *r = c.reuseIdentifier; if (!r) return; NSMutableArray *a = _pool[r]; if (!a) _pool[r] = a = [NSMutableArray array]; [a addObject:c]; }
- (void)layoutSubviews { [super layoutSubviews]; CGRect b = self.bounds; if (!_loaded || b.size.width != _size.width || b.size.height != _size.height) { for (id k in [_visible allKeys]) [self _recycle:_visible[k]]; [_visible removeAllObjects]; [self _measure]; } _backgroundView.frame = b; NSMutableDictionary *keep = [NSMutableDictionary dictionary]; int *want = malloc(sizeof(int) * (_count + 1)), n = 0; for (int i = 0; i < _count; i++) { CGRect f = _items[i].frame; if (f.origin.x < b.origin.x + b.size.width && f.origin.x + f.size.width > b.origin.x && f.origin.y < b.origin.y + b.size.height && f.origin.y + f.size.height > b.origin.y) { want[n++] = i; NSIndexPath *k = [NSIndexPath indexPathForRow:_items[i].item inSection:_items[i].section]; if (_visible[k]) keep[k] = _visible[k]; } } for (id k in [_visible allKeys]) if (!keep[k]) [self _recycle:_visible[k]]; for (int j = 0; j < n; j++) { struct Item *i = &_items[want[j]]; NSIndexPath *k = [NSIndexPath indexPathForRow:i->item inSection:i->section]; UIView *v = keep[k]; if (!v) { v = [(id)_dataSource collectionView:self cellForItemAtIndexPath:k]; if (!v) continue; keep[k] = v; [self addSubview:v]; } if (!IPRectEqual(v.frame, i->frame)) v.frame = i->frame; } free(want); _visible = keep; }
- (id)cellForItemAtIndexPath:(NSIndexPath *)p { return _visible[p]; } - (NSArray *)visibleCells { return [_visible allValues]; } - (void)reloadItemsAtIndexPaths:(id)a { [self _ip_invalidate]; } - (void)insertItemsAtIndexPaths:(id)a { [self _ip_invalidate]; } - (void)deleteItemsAtIndexPaths:(id)a { [self _ip_invalidate]; } - (void)reloadSections:(id)a { [self _ip_invalidate]; } - (void)performBatchUpdates:(void (^)(void))u completion:(void (^)(BOOL))c { if (u) u(); [self _ip_invalidate]; if (c) c(YES); } - (void)deselectItemAtIndexPath:(NSIndexPath *)p animated:(BOOL)a { [(UICollectionViewCell *)_visible[p] setSelected:NO]; } - (void)setAllowsMultipleSelection:(BOOL)b {} - (NSIndexPath *)indexPathForItemAtPoint:(CGPoint)p { for (int i = 0; i < _count; i++) if (CGRectContainsPoint(_items[i].frame, p)) return [NSIndexPath indexPathForRow:_items[i].item inSection:_items[i].section]; return nil; } - (NSIndexPath *)indexPathForCell:(id)c { for (id k in [_visible allKeys]) if (_visible[k] == c) return k; return nil; }
- (void)touchesBegan:(id)t withEvent:(id)e { [super touchesBegan:t withEvent:e]; UITouch *x = [(NSSet *)t anyObject]; _down = [x locationInView:nil]; _pressed = [self indexPathForItemAtPoint:[x locationInView:self]]; [(UICollectionViewCell *)_visible[_pressed] setHighlighted:YES]; } - (void)touchesMoved:(id)t withEvent:(id)e { [super touchesMoved:t withEvent:e]; CGPoint p = [(UITouch *)[(NSSet *)t anyObject] locationInView:nil]; if (_pressed && fabs(p.x - _down.x) + fabs(p.y - _down.y) > 12) { [(UICollectionViewCell *)_visible[_pressed] setHighlighted:NO]; _pressed = nil; } }
- (void)touchesEnded:(id)t withEvent:(id)e { [super touchesEnded:t withEvent:e]; NSIndexPath *p = _pressed; _pressed = nil; if (!p) return; UICollectionViewCell *c = _visible[p]; c.highlighted = NO; for (UICollectionViewCell *o in [_visible allValues]) if (o != c) o.selected = NO; c.selected = YES; id d = self.delegate; if (HAS(d, collectionView:didSelectItemAtIndexPath:)) [d collectionView:self didSelectItemAtIndexPath:p]; }
@end
