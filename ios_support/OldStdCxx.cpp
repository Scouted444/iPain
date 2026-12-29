/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
// The parts of libstdc++, the C++ library before libc++, that 64-bit libraries
// still use. iOS had it until iOS 12, and CydiaSubstrate needs it. The compiler
// builds most of it into the program, so what's here has to have exactly the
// same layout: strings that share their text, and streams with buffers.
//
// This is also why there are no headers: those of libc++ have different names
// for everything (std::__1), and so the two don't get in each other's way.
typedef __SIZE_TYPE__ size_t;
typedef long streamsize;
typedef long long streamoff;
extern "C" { void *malloc(size_t); void free(void *); void *memcpy(void *, const void *, size_t); void *memmove(void *, const void *, size_t); size_t strlen(const char *); }
typedef union { char bytes[128]; long long align; } __mbstate_t;
/// Throws std::length_error. It's a method, but doesn't use the object.
extern "C" [[noreturn]] void throwLengthError(const void *) __asm__("__ZNKSt3__121__basic_string_commonILb1EE20__throw_length_errorEv");

namespace std {
void __throw_length_error(const char *) { throwLengthError(0); }

// === Strings ===
// A string is a pointer to its text. Before the text there's a _Rep.
template<class C> struct char_traits {};
template<class C> struct allocator {};
template<class C, class T, class A> struct basic_string {
	struct _Rep {
		size_t length, capacity;
		/// How many others use this: -1 if it can't be shared
		int others;
		static size_t _S_empty_rep_storage[4];
		static _Rep *empty() { return (_Rep *)_S_empty_rep_storage; }
		C *text() { return (C *)(this + 1); }
		static _Rep *create(size_t capacity) {
			if (capacity > 0x3ffffffffffffff9) __throw_length_error("basic_string::_S_create");
			_Rep *r = (_Rep *)malloc(sizeof(_Rep) + capacity + 1);
			r->length = 0; r->capacity = capacity; r->others = 0; return r;
		}
		void _M_destroy(const A &);
		void release() { if (this != empty() && __atomic_fetch_add(&others, -1, __ATOMIC_ACQ_REL) <= 0) _M_destroy(A()); }
		/// For another string with the same text
		C *share() {
			if (others < 0) { _Rep *r = create(length); memcpy(r->text(), text(), length); r->finish(length); return r->text(); }
			if (this != empty()) __atomic_fetch_add(&others, 1, __ATOMIC_ACQ_REL);
			return text();
		}
		void finish(size_t n) { if (this == empty()) return; others = 0; length = n; text()[n] = 0; }
	};
	C *p;
	_Rep *rep() const { return (_Rep *)p - 1; }
	void start(const C *s, size_t n) { if (!n) { p = _Rep::empty()->text(); return; } _Rep *r = _Rep::create(n); memcpy(r->text(), s, n); r->finish(n); p = r->text(); }
	/// Replace a part of the text. The new text can be from this string.
	basic_string &replace(size_t at, size_t removed, const C *s, size_t n) {
		_Rep *old = rep(); size_t rest = old->length - at - removed, length = at + n + rest;
		if (n > 0x3ffffffffffffff9 - (at + rest)) __throw_length_error("basic_string::_M_replace");
		if (!length) { old->release(); p = _Rep::empty()->text(); return *this; }
		bool inside = s >= p && s <= p + old->length;
		if (old == _Rep::empty() || old->others > 0 || length > old->capacity || inside) {
			size_t capacity = length > old->capacity && length < old->capacity * 2 ? old->capacity * 2 : length > old->capacity ? length : old->capacity;
			_Rep *r = _Rep::create(capacity); memcpy(r->text(), p, at); memcpy(r->text() + at, s, n); memcpy(r->text() + at + n, p + at + removed, rest);
			r->finish(length); p = r->text(); old->release();
		} else { memmove(p + at + n, p + at + removed, rest); memcpy(p + at, s, n); old->finish(length); }
		return *this;
	}
	basic_string(const C *s, const A &);
	basic_string(const C *s, size_t n, const A &);
	basic_string(const basic_string &);
	void _M_leak_hard();
	void swap(basic_string &);
	basic_string &append(const C *, size_t);
	basic_string &append(const basic_string &);
	basic_string &assign(const basic_string &);
	basic_string &insert(size_t, const C *, size_t);
};
template<class C, class T, class A> size_t basic_string<C, T, A>::_Rep::_S_empty_rep_storage[4];
template<class C, class T, class A> void basic_string<C, T, A>::_Rep::_M_destroy(const A &) { free(this); }
template<class C, class T, class A> basic_string<C, T, A>::basic_string(const C *s, const A &) { start(s, strlen(s)); }
template<class C, class T, class A> basic_string<C, T, A>::basic_string(const C *s, size_t n, const A &) { start(s, n); }
template<class C, class T, class A> basic_string<C, T, A>::basic_string(const basic_string &o) : p(o.rep()->share()) {}
/// Before the app gets to change single characters, the text has to be unique.
template<class C, class T, class A> void basic_string<C, T, A>::_M_leak_hard() {
	_Rep *old = rep(); if (old == _Rep::empty()) return;
	if (old->others > 0) { start(p, old->length); old->release(); }
	rep()->others = -1;
}
template<class C, class T, class A> void basic_string<C, T, A>::swap(basic_string &o) { if (rep()->others < 0) rep()->others = 0; if (o.rep()->others < 0) o.rep()->others = 0; C *t = p; p = o.p; o.p = t; }
template<class C, class T, class A> basic_string<C, T, A> &basic_string<C, T, A>::append(const C *s, size_t n) { return n ? replace(rep()->length, 0, s, n) : *this; }
template<class C, class T, class A> basic_string<C, T, A> &basic_string<C, T, A>::append(const basic_string &o) { return append(o.p, o.rep()->length); }
template<class C, class T, class A> basic_string<C, T, A> &basic_string<C, T, A>::assign(const basic_string &o) { if (p != o.p) { C *n = o.rep()->share(); rep()->release(); p = n; } return *this; }
template<class C, class T, class A> basic_string<C, T, A> &basic_string<C, T, A>::insert(size_t at, const C *s, size_t n) { if (at > rep()->length) __throw_length_error("basic_string::insert"); return replace(at, 0, s, n); }
typedef basic_string<char, char_traits<char>, allocator<char> > string;

// === Streams ===
// There's only one locale, and nothing here looks at it.
struct locale { void *implementation; locale(); locale(const locale &o) : implementation(o.implementation) {} ~locale(); };
locale::locale() : implementation(0) {}
locale::~locale() {}
struct ios_base { struct Init { Init(); ~Init(); }; };
ios_base::Init::Init() {}
ios_base::Init::~Init() {}
enum _Ios_Openmode { in = 8, out = 16 };
enum _Ios_Seekdir { beg, cur, end };
template<class S> struct fpos { streamoff offset; S state; fpos(streamoff o) : offset(o), state() {} };
typedef fpos<__mbstate_t> streampos;

// The order of the virtual methods matters, and so do the names.
template<class C, class T> struct basic_streambuf {
	C *inStart, *inNext, *inEnd, *outStart, *outNext, *outEnd; locale loc;
	basic_streambuf() : inStart(0), inNext(0), inEnd(0), outStart(0), outNext(0), outEnd(0) {}
	virtual ~basic_streambuf();
	virtual void imbue(const locale &);
	virtual basic_streambuf *setbuf(C *, streamsize);
	virtual streampos seekoff(streamoff, _Ios_Seekdir, _Ios_Openmode);
	virtual streampos seekpos(streampos, _Ios_Openmode);
	virtual int sync();
	virtual streamsize showmanyc();
	virtual streamsize xsgetn(C *, streamsize);
	virtual int underflow();
	virtual int uflow();
	virtual int pbackfail(int);
	virtual streamsize xsputn(const C *, streamsize);
	virtual int overflow(int);
};
template<class C, class T> basic_streambuf<C, T>::~basic_streambuf() {}
template<class C, class T> void basic_streambuf<C, T>::imbue(const locale &) {}
template<class C, class T> basic_streambuf<C, T> *basic_streambuf<C, T>::setbuf(C *, streamsize) { return this; }
template<class C, class T> streampos basic_streambuf<C, T>::seekoff(streamoff, _Ios_Seekdir, _Ios_Openmode) { return streampos(-1); }
template<class C, class T> streampos basic_streambuf<C, T>::seekpos(streampos, _Ios_Openmode) { return streampos(-1); }
template<class C, class T> int basic_streambuf<C, T>::sync() { return 0; }
template<class C, class T> streamsize basic_streambuf<C, T>::showmanyc() { return 0; }
template<class C, class T> streamsize basic_streambuf<C, T>::xsgetn(C *o, streamsize n) {
	streamsize done = 0;
	while (done < n) {
		if (inNext < inEnd) { streamsize k = inEnd - inNext; if (k > n - done) k = n - done; memcpy(o + done, inNext, k); inNext += k; done += k; }
		else { int c = uflow(); if (c == -1) break; o[done++] = c; }
	}
	return done;
}
template<class C, class T> int basic_streambuf<C, T>::underflow() { return -1; }
template<class C, class T> int basic_streambuf<C, T>::uflow() { return underflow() == -1 ? -1 : (unsigned char)*inNext++; }
template<class C, class T> int basic_streambuf<C, T>::pbackfail(int) { return -1; }
template<class C, class T> streamsize basic_streambuf<C, T>::xsputn(const C *s, streamsize n) {
	streamsize done = 0;
	while (done < n) {
		if (outNext < outEnd) { streamsize k = outEnd - outNext; if (k > n - done) k = n - done; memcpy(outNext, s + done, k); outNext += k; done += k; }
		else { if (overflow((unsigned char)s[done]) == -1) break; done++; }
	}
	return done;
}
template<class C, class T> int basic_streambuf<C, T>::overflow(int) { return -1; }

/// The text is between the start of the output, and the furthest that reading
/// or writing got. `text` is only where that memory comes from.
template<class C, class T, class A> struct basic_stringbuf : basic_streambuf<C, T> {
	_Ios_Openmode mode; basic_string<C, T, A> text;
	using basic_streambuf<C, T>::inStart; using basic_streambuf<C, T>::inNext; using basic_streambuf<C, T>::inEnd;
	using basic_streambuf<C, T>::outStart; using basic_streambuf<C, T>::outNext; using basic_streambuf<C, T>::outEnd;
	basic_string<C, T, A> str() const;
	void update() { if (outNext && outNext > inEnd) { if (mode & in) inEnd = outNext; else inStart = inNext = inEnd = outNext; } }
	virtual ~basic_stringbuf();
	virtual basic_streambuf<C, T> *setbuf(C *, streamsize);
	virtual streampos seekoff(streamoff, _Ios_Seekdir, _Ios_Openmode);
	virtual streampos seekpos(streampos, _Ios_Openmode);
	virtual streamsize showmanyc();
	virtual int underflow();
	virtual int pbackfail(int);
	virtual int overflow(int);
};
template<class C, class T, class A> basic_string<C, T, A> basic_stringbuf<C, T, A>::str() const {
	if (outNext) return basic_string<C, T, A>(outStart, (outNext > inEnd ? outNext : inEnd) - outStart, A());
	return text;
}
template<class C, class T, class A> basic_stringbuf<C, T, A>::~basic_stringbuf() { text.rep()->release(); }
template<class C, class T, class A> basic_streambuf<C, T> *basic_stringbuf<C, T, A>::setbuf(C *, streamsize) { return this; }
template<class C, class T, class A> streampos basic_stringbuf<C, T, A>::seekoff(streamoff o, _Ios_Seekdir from, _Ios_Openmode which) {
	bool i = mode & which & in, u = mode & which & out; if ((!i && !u) || (i && u && from == cur)) return streampos(-1);
	C *start = i ? inStart : outStart; if (!start && o) return streampos(-1);
	update(); streamoff size = inEnd - start, to = o + (from == beg ? 0 : from == end ? size : i ? inNext - start : outNext - start);
	if (to < 0 || to > size) return streampos(-1);
	if (i) inNext = inStart + to; if (u) outNext = outStart + to; return streampos(to);
}
template<class C, class T, class A> streampos basic_stringbuf<C, T, A>::seekpos(streampos p, _Ios_Openmode which) { return seekoff(p.offset, beg, which); }
template<class C, class T, class A> streamsize basic_stringbuf<C, T, A>::showmanyc() { if (!(mode & in)) return -1; update(); return inEnd - inNext; }
template<class C, class T, class A> int basic_stringbuf<C, T, A>::underflow() { if (!(mode & in)) return -1; update(); return inNext < inEnd ? (unsigned char)*inNext : -1; }
template<class C, class T, class A> int basic_stringbuf<C, T, A>::pbackfail(int c) {
	if (inNext <= inStart) return -1;
	if (c != -1 && (unsigned char)inNext[-1] != (unsigned char)c) { if (!(mode & out)) return -1; inNext[-1] = c; }
	inNext--; return c == -1 ? 0 : c;
}
template<class C, class T, class A> int basic_stringbuf<C, T, A>::overflow(int c) {
	if (!(mode & out)) return -1; if (c == -1) return 0;
	if (outNext >= outEnd) {
		size_t used = outNext - outStart, valid = (outNext > inEnd ? outNext : inEnd) - outStart, read = inNext - inStart, capacity = (outEnd - outStart) * 2; if (!outNext) used = valid = 0; if (capacity < 512) capacity = 512;
		typename basic_string<C, T, A>::_Rep *r = basic_string<C, T, A>::_Rep::create(capacity), *old = text.rep(); memcpy(r->text(), outStart, valid); r->finish(valid);
		text.p = r->text(); outStart = text.p; outNext = outStart + used; outEnd = outStart + capacity;
		if (mode & in) { inStart = outStart; inNext = inStart + read; inEnd = outStart + valid; } else inStart = inNext = inEnd = outStart + valid;
		old->release();
	}
	*outNext++ = c; return (unsigned char)c;
}
template struct basic_string<char, char_traits<char>, allocator<char> >;
template struct basic_streambuf<char, char_traits<char> >;
template struct basic_stringbuf<char, char_traits<char>, allocator<char> >;

// === Sorted trees, for std::map and std::set ===
// The header's parent is the root, and its left and right are the first and the
// last node. The header is red, unlike the root.
enum _Rb_tree_color { red, black };
struct _Rb_tree_node_base { _Rb_tree_color color; _Rb_tree_node_base *parent, *left, *right; };
typedef _Rb_tree_node_base Node;
Node *_Rb_tree_increment(Node *x) {
	if (x->right) { x = x->right; while (x->left) x = x->left; return x; }
	Node *y = x->parent; while (x == y->right) { x = y; y = y->parent; }
	return x->right != y ? y : x;
}
const Node *_Rb_tree_increment(const Node *x) { return _Rb_tree_increment((Node *)x); }
Node *_Rb_tree_decrement(Node *x) {
	if (x->color == red && x->parent->parent == x) return x->right;
	if (x->left) { x = x->left; while (x->right) x = x->right; return x; }
	Node *y = x->parent; while (x == y->left) { x = y; y = y->parent; }
	return y;
}
const Node *_Rb_tree_decrement(const Node *x) { return _Rb_tree_decrement((Node *)x); }
/// Move a node down, to the left or right, and one of its children up.
static void rotate(Node *x, bool left, Node *&root) {
	Node *y = left ? x->right : x->left, *middle = left ? y->left : y->right;
	(left ? x->right : x->left) = middle; if (middle) middle->parent = x;
	y->parent = x->parent;
	if (x == root) root = y; else if (x == x->parent->left) x->parent->left = y; else x->parent->right = y;
	(left ? y->left : y->right) = x; x->parent = y;
}
void _Rb_tree_insert_and_rebalance(bool left, Node *x, Node *p, Node &header) {
	Node *&root = header.parent;
	x->parent = p; x->left = x->right = 0; x->color = red;
	if (left) { p->left = x; if (p == &header) { header.parent = x; header.right = x; } else if (p == header.left) header.left = x; }
	else { p->right = x; if (p == header.right) header.right = x; }
	while (x != root && x->parent->color == red) {
		Node *g = x->parent->parent; bool onLeft = x->parent == g->left; Node *uncle = onLeft ? g->right : g->left;
		if (uncle && uncle->color == red) { x->parent->color = uncle->color = black; g->color = red; x = g; continue; }
		if (x == (onLeft ? x->parent->right : x->parent->left)) { x = x->parent; rotate(x, onLeft, root); }
		x->parent->color = black; g->color = red; rotate(g, !onLeft, root);
	}
	root->color = black;
}
}
