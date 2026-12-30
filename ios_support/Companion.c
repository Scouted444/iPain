/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
// What the second screen shows, see src/companion.rs. This asks the running
// game, using the reflection functions that every Unity game with IL2CPP has.
// Names of classes and methods are specific to a game. If one doesn't exist in
// some version of it, that part stays empty.
#include <stddef.h>
#include <stdint.h>
void *dlsym(void *, const char *); int strcmp(const char *, const char *); size_t strlen(const char *); void *memcpy(void *, const void *, size_t); void *memset(void *, int, size_t); int snprintf(char *, size_t, const char *, ...);

// Provided by the emulator. The first row of pixels is at the bottom.
void _ipain_companion_text(const char *text);
void _ipain_companion_image(int32_t kind, int32_t width, int32_t height, const void *pixels);
enum { IMAGE_ITEMS = 0, IMAGE_MAP = 1 };

typedef struct Object Object; typedef struct Class Class; typedef struct Method Method; typedef struct Field Field; typedef struct Type Type;
typedef struct { float x, y, z; } Vector3; typedef struct { float x, y, z, w; } Vector4; typedef struct { Vector3 center, extents; } Bounds;

#define FUNCTIONS(X) X(void *, il2cpp_domain_get, (void)) X(void **, il2cpp_domain_get_assemblies, (void *, size_t *)) X(void *, il2cpp_assembly_get_image, (void *)) \
	X(Class *, il2cpp_class_from_name, (void *, const char *, const char *)) X(Class *, il2cpp_class_get_parent, (Class *)) X(Class *, il2cpp_object_get_class, (Object *)) X(const Type *, il2cpp_class_get_type, (Class *)) X(Object *, il2cpp_type_get_object, (const Type *)) \
	X(const Method *, il2cpp_class_get_methods, (Class *, void **)) X(const char *, il2cpp_method_get_name, (const Method *)) X(uint32_t, il2cpp_method_get_param_count, (const Method *)) X(const Type *, il2cpp_method_get_param, (const Method *, uint32_t)) X(char *, il2cpp_type_get_name, (const Type *)) X(void, il2cpp_free, (void *)) X(int, il2cpp_method_is_generic, (const Method *)) \
	X(Field *, il2cpp_class_get_field_from_name, (Class *, const char *)) X(size_t, il2cpp_field_get_offset, (Field *)) \
	X(Object *, il2cpp_runtime_invoke, (const Method *, void *, void **, Object **)) X(void *, il2cpp_object_unbox, (Object *)) X(Object *, il2cpp_object_new, (Class *)) X(uint32_t, il2cpp_array_length, (Object *)) X(uint32_t, il2cpp_array_object_header_size, (void)) \
	X(const uint16_t *, il2cpp_string_chars, (Object *)) X(int32_t, il2cpp_string_length, (Object *)) X(Object *, il2cpp_string_new, (const char *)) X(uint32_t, il2cpp_gchandle_new, (Object *, int)) X(Object *, il2cpp_gchandle_get_target, (uint32_t))
#define DECLARE(ret, name, args) static ret (*name) args;
FUNCTIONS(DECLARE)
static int load(void) {
	static int state; if (state) return state > 0;
	state = -1;
#define LOAD(ret, name, args) if (!(name = dlsym((void *)-2, #name))) return 0;
	FUNCTIONS(LOAD)
	state = 1; return 1;
}

// Looking for something is slow, and all names here are constants, so remember
// the results by the addresses of the names.
static struct { const void *a, *b, *c, *result; } cache[512];
static const void **cached(const void *a, const void *b, const void *c, int *isKnown) {
	uint32_t i = (uint32_t)(((uintptr_t)a >> 3) * 31 + (uintptr_t)b * 7 + (uintptr_t)c * 13), tries = 0;
	for (;; i++) {
		i %= sizeof cache / sizeof *cache;
		if (cache[i].a == a && cache[i].b == b && cache[i].c == c) { *isKnown = 1; return &cache[i].result; }
		if (!cache[i].a || ++tries == 64) { cache[i].a = a; cache[i].b = b; cache[i].c = c; cache[i].result = 0; *isKnown = 0; return &cache[i].result; }
	}
}

static Class *searchClass(const char *space, const char *name) {
	size_t count = 0; void **assemblies = il2cpp_domain_get_assemblies(il2cpp_domain_get(), &count);
	for (size_t i = 0; i < count; i++) { Class *c = il2cpp_class_from_name(il2cpp_assembly_get_image(assemblies[i]), space, name); if (c) return c; }
	return 0;
}
static Class *findClass(const char *space, const char *name) {
	int isKnown; const void **result = cached(space, name, 0, &isKnown); if (!isKnown || !*result) *result = searchClass(space, name);
	return (Class *)*result;
}
// `types` are the names of the parameters without namespaces, like "Single,Rect".
static const Method *searchMethod(Class *c, const char *name, const char *types) {
	for (; c; c = il2cpp_class_get_parent(c)) {
		void *iterator = 0; const Method *m;
		while ((m = il2cpp_class_get_methods(c, &iterator))) {
			if (strcmp(il2cpp_method_get_name(m), name) || il2cpp_method_is_generic(m)) continue;
			const char *rest = types; int matches = 1; uint32_t count = il2cpp_method_get_param_count(m);
			for (uint32_t i = 0; i < count && matches; i++) {
				char *full = il2cpp_type_get_name(il2cpp_method_get_param(m, i)), *type = full;
				for (char *p = full; *p; p++) if (*p == '.') type = p + 1;
				size_t length = strlen(type);
				for (size_t j = 0; j < length; j++) if (rest[j] != type[j]) { matches = 0; break; }
				if (matches) { rest += length; if (*rest == ',') rest++; else if (*rest) matches = 0; }
				il2cpp_free(full);
			}
			if (matches && !*rest) return m;
		}
	}
	return 0;
}
static const Method *findMethod(Class *c, const char *name, const char *types) {
	if (!c) return 0;
	int isKnown; const void **result = cached(c, name, types, &isKnown); if (!isKnown) *result = searchMethod(c, name, types);
	return (const Method *)*result;
}
// Returns null if the method doesn't exist, returns null, or fails.
static Object *invoke(const Method *m, void *object, void **arguments) {
	if (!m) return 0;
	Object *exception = 0, *result = il2cpp_runtime_invoke(m, object, arguments, &exception); return exception ? 0 : result;
}
static Object *callStatic(Class *c, const char *name) { return c ? invoke(findMethod(c, name, ""), 0, 0) : 0; }
static Object *call(Object *object, const char *name) { return object ? invoke(findMethod(il2cpp_object_get_class(object), name, ""), object, 0) : 0; }
static Object *call1(Object *object, const char *name, const char *type, void *argument) { void *arguments[] = {argument}; return object ? invoke(findMethod(il2cpp_object_get_class(object), name, type), object, arguments) : 0; }
static int truth(Object *boxed) { return boxed && *(uint8_t *)il2cpp_object_unbox(boxed); }
static int32_t integer(Object *boxed, int32_t otherwise) { return boxed ? *(int32_t *)il2cpp_object_unbox(boxed) : otherwise; }
static Object *field(Object *object, const char *name) {
	for (Class *c = object ? il2cpp_object_get_class(object) : 0; c; c = il2cpp_class_get_parent(c)) { Field *f = il2cpp_class_get_field_from_name(c, name); if (f) return *(Object **)((char *)object + il2cpp_field_get_offset(f)); }
	return 0;
}
static Object **elements(Object *array) { return (Object **)((char *)array + il2cpp_array_object_header_size()); }
// Get what's in a List<T>.
static uint32_t listOf(Object *list, Object ***items) {
	Object *array = field(list, "_items"); if (!array) return 0;
	uint32_t count = (uint32_t)integer(call(list, "get_Count"), 0), size = il2cpp_array_length(array);
	*items = elements(array); return count < size ? count : size;
}
// Unity's objects can be destroyed while something still refers to them.
static int exists(Object *object) {
	if (!object) return 0;
	static const Method *m; if (!m) m = findMethod(findClass("UnityEngine", "Object"), "op_Implicit", "Object");
	void *arguments[] = {object}; return truth(invoke(m, 0, arguments));
}
static uint32_t keep(Object *object) { return object ? il2cpp_gchandle_new(object, 0) : 0; }
static Object *kept(uint32_t handle) { Object *object = handle ? il2cpp_gchandle_get_target(handle) : 0; return exists(object) ? object : 0; }

static char text[16384]; static size_t used;
static void add(const char *string) { size_t length = strlen(string); if (used + length < sizeof text) { memcpy(text + used, string, length + 1); used += length; } }
static void addNumber(int32_t number) { char buffer[16]; snprintf(buffer, sizeof buffer, "%d", number); add(buffer); }
static void addString(Object *string) {
	if (!string) return;
	const uint16_t *c = il2cpp_string_chars(string); int32_t length = il2cpp_string_length(string);
	for (int32_t i = 0; i < length && used + 5 < sizeof text; i++) {
		uint32_t u = c[i]; if (u >= 0xd800 && u < 0xdc00 && i + 1 < length) u = 0x10000 + ((u - 0xd800) << 10) + (c[++i] - 0xdc00);
		if (u < 32) u = ' ';
		if (u < 0x80) text[used++] = u; else if (u < 0x800) { text[used++] = 0xc0 | u >> 6; text[used++] = 0x80 | (u & 63); } else if (u < 0x10000) { text[used++] = 0xe0 | u >> 12; text[used++] = 0x80 | (u >> 6 & 63); text[used++] = 0x80 | (u & 63); } else { text[used++] = 0xf0 | u >> 18; text[used++] = 0x80 | (u >> 12 & 63); text[used++] = 0x80 | (u >> 6 & 63); text[used++] = 0x80 | (u & 63); }
	}
	text[used] = 0;
}

// === Drawing with the game's own camera ===
// Everything for this is far away from where the game takes place.
#define FAR_AWAY 6000.0f
static uint32_t cameraHandle;
static Object *newObject(const char *name) {
	Class *c = findClass("UnityEngine", "GameObject"); Object *object = il2cpp_object_new(c); void *arguments[] = {il2cpp_string_new(name)};
	invoke(findMethod(c, ".ctor", "String"), object, arguments); return object;
}
static Object *typeOf(const char *name) { Class *c = findClass("UnityEngine", name); return c ? il2cpp_type_get_object(il2cpp_class_get_type(c)) : 0; }
static void setPosition(Object *object, Vector3 position) { call1(call(object, "get_transform"), "set_position", "Vector3", &position); }
static void destroy(Object *object) { void *arguments[] = {object}; if (object) invoke(findMethod(findClass("UnityEngine", "Object"), "DestroyImmediate", "Object"), 0, arguments); }
static void setActive(Object *object, int active) { uint8_t value = active; call1(object, "SetActive", "Boolean", &value); }

static Object *camera(void) {
	Object *camera = kept(cameraHandle); if (camera) return camera;
	Object *object = newObject("iPain"); void *arguments[] = {object};
	invoke(findMethod(findClass("UnityEngine", "Object"), "DontDestroyOnLoad", "Object"), 0, arguments);
	camera = call1(object, "AddComponent", "Type", typeOf("Camera")); if (!camera) return 0;
	uint8_t no = 0, yes = 1; int32_t solid = 2, everything = -1; Vector4 clear = {0, 0, 0, 0}; float near = 0.1f, far = 400;
	call1(camera, "set_enabled", "Boolean", &no); call1(camera, "set_orthographic", "Boolean", &yes); call1(camera, "set_clearFlags", "CameraClearFlags", &solid); call1(camera, "set_backgroundColor", "Color", &clear); call1(camera, "set_cullingMask", "Int32", &everything); call1(camera, "set_nearClipPlane", "Single", &near); call1(camera, "set_farClipPlane", "Single", &far); call1(camera, "set_allowHDR", "Boolean", &no); call1(camera, "set_allowMSAA", "Boolean", &no);
	cameraHandle = keep(camera); return camera;
}
// Draw what's around a point. The result is an array of pixels.
static Object *draw(Vector3 center, float halfHeight, int32_t width, int32_t height) {
	Object *cam = camera(); if (!cam) return 0;
	Class *targetClass = findClass("UnityEngine", "RenderTexture"), *textureClass = findClass("UnityEngine", "Texture2D");
	int32_t depth = 24, format = 4 /* RGBA32 */; uint8_t no = 0;
	Object *target = il2cpp_object_new(targetClass), *texture = il2cpp_object_new(textureClass);
	void *size[] = {&width, &height, &depth}; invoke(findMethod(targetClass, ".ctor", "Int32,Int32,Int32"), target, size);
	void *layout[] = {&width, &height, &format, &no}; invoke(findMethod(textureClass, ".ctor", "Int32,Int32,TextureFormat,Boolean"), texture, layout);

	setPosition(call(cam, "get_gameObject"), (Vector3){center.x, center.y, center.z - 200});
	call1(cam, "set_orthographicSize", "Single", &halfHeight);
	call1(cam, "set_targetTexture", "RenderTexture", target); call(cam, "Render"); call1(cam, "set_targetTexture", "RenderTexture", 0);

	Object *before = callStatic(targetClass, "get_active"); const Method *setTarget = findMethod(targetClass, "set_active", "RenderTexture");
	void *argument[] = {target}; invoke(setTarget, 0, argument);
	Vector4 area = {0, 0, width, height}; int32_t zero = 0; void *copy[] = {&area, &zero, &zero};
	invoke(findMethod(textureClass, "ReadPixels", "Rect,Int32,Int32"), texture, copy);
	argument[0] = before; invoke(setTarget, 0, argument);
	Object *pixels = call(texture, "GetPixels32"); destroy(texture); destroy(target);
	return pixels && il2cpp_array_length(pixels) == (uint32_t)(width * height) ? pixels : 0;
}

// === Sneaky Sasquatch ===
#define COLUMNS 6
#define ROWS 6
#define CELL 176
static Class *gameModel, *gameController, *database;
static struct { Object *data, *sprite; int32_t count; } stacks[COLUMNS * ROWS]; static uint32_t stackCount; static uint64_t drawnItems;

static uint64_t readItems(void) {
	Object **items = 0; uint32_t count = listOf(call(callStatic(gameModel, "get_Inventory"), "get_ItemInstances"), &items); uint64_t hash = 1469598103934665603u; stackCount = 0;
	for (uint32_t i = 0; i < count; i++) {
		Object *data = call(items[i], "get_Data"); if (!exists(data)) continue;
		uint32_t j = 0; while (j < stackCount && stacks[j].data != data) j++;
		if (j == stackCount) {
			if (stackCount == COLUMNS * ROWS) continue;
			// Books and maps don't have one. They aren't in the bag itself in the game either.
			Object *sprite = field(data, "mainSprite"); if (!exists(sprite)) sprite = field(data, "worldSprite"); if (!exists(sprite)) continue;
			stacks[stackCount].data = data; stacks[stackCount].sprite = sprite; stacks[stackCount++].count = 0; hash = (hash ^ (uintptr_t)data) * 1099511628211u;
		}
		stacks[j].count++;
	}
	return hash;
}
static void drawItems(void) {
	Object *parent = newObject("iPain items"); Vector3 middle = {FAR_AWAY, FAR_AWAY, 0};
	for (uint32_t i = 0; i < stackCount; i++) {
		Object *sprite = stacks[i].sprite, *boxed = call(sprite, "get_bounds"); if (!boxed) continue;
		Bounds bounds = *(Bounds *)il2cpp_object_unbox(boxed); float extent = bounds.extents.x > bounds.extents.y ? bounds.extents.x : bounds.extents.y; if (!(extent > 0)) continue;
		Object *object = newObject("item"), *renderer = call1(object, "AddComponent", "Type", typeOf("SpriteRenderer")); call1(renderer, "set_sprite", "Sprite", sprite);
		float scale = 0.46f / extent; Vector3 scales = {scale, scale, 1}; Object *transform = call(object, "get_transform");
		call1(transform, "set_parent", "Transform", call(parent, "get_transform")); call1(transform, "set_localScale", "Vector3", &scales);
		setPosition(object, (Vector3){middle.x - COLUMNS / 2.0f + 0.5f + i % COLUMNS - bounds.center.x * scale, middle.y + ROWS / 2.0f - 0.5f - i / COLUMNS - bounds.center.y * scale, 0});
	}
	Object *pixels = draw(middle, ROWS / 2.0f, COLUMNS * CELL, ROWS * CELL); destroy(parent);
	if (pixels) _ipain_companion_image(IMAGE_ITEMS, COLUMNS * CELL, ROWS * CELL, elements(pixels));
}

static uint32_t mapHandle; static Vector3 mapCenter; static float mapHalfWidth, mapHalfHeight; static Object *drawnLevel;
#define MAP_WIDTH 1200
// Load the map that's in the backpack, unless the player hasn't found it yet.
static Object *map(void) {
	Object *instance = kept(mapHandle); if (instance) return instance;
	static int failures; if (failures > 3) return 0; // This isn't the version of the game it's for.
	Object *data = field(callStatic(database, "get_MapDataLibrary"), "campgroundMap"); if (!data) return 0;
	void *model = callStatic(gameModel, "get_RootModel"); if (!truth(call1(data, "IsUnlocked", "GameModel", model))) return 0;
	failures++; Object *prefab = call(field(data, "mapGameObject"), "LoadGameObject"); if (!exists(prefab)) return 0;
	Vector3 position = {-FAR_AWAY, FAR_AWAY, 0}; Vector4 rotation = {0, 0, 0, 1}; void *arguments[] = {prefab, &position, &rotation};
	instance = invoke(findMethod(findClass("UnityEngine", "Object"), "Instantiate", "Object,Vector3,Quaternion"), 0, arguments); if (!exists(instance)) return 0;
	setActive(instance, 1);
	if (mapHalfWidth) { failures = 0; mapHandle = keep(instance); drawnLevel = 0; return instance; }
	// The game's drawings don't know their own size, so look where something is.
	enum { SIZE = 512 }; float half = 32; int left, right, bottom, top;
	for (;; half *= 2) {
		Object *pixels = half < 3000 ? draw(position, half, SIZE, SIZE) : 0; if (!pixels) { destroy(instance); return 0; }
		const uint8_t *pixel = (const uint8_t *)elements(pixels); left = bottom = SIZE; right = top = -1;
		for (int y = 0; y < SIZE; y++) for (int x = 0; x < SIZE; x++) if (pixel[(y * SIZE + x) * 4 + 3] > 128) { if (x < left) left = x; if (x > right) right = x; if (y < bottom) bottom = y; if (y > top) top = y; }
		if (right < left || (left > 0 && bottom > 0 && right < SIZE - 1 && top < SIZE - 1)) break;
	}
	if (right <= left || top <= bottom) { destroy(instance); return 0; }
	const float unit = half * 2 / SIZE; mapHalfWidth = (right + 1 - left) * unit / 2; mapHalfHeight = (top + 1 - bottom) * unit / 2;
	mapCenter = (Vector3){position.x - half + (left + right + 1) * unit / 2, position.y - half + (bottom + top + 1) * unit / 2, 0};
	failures = 0; mapHandle = keep(instance); drawnLevel = 0; return instance;
}
static void addPin(Object *instance, Object *level) {
	Class *areaMap = findClass("", "UIAreaMap"); if (!areaMap || !level) return;
	Object *component = call1(instance, "GetComponent", "Type", il2cpp_type_get_object(il2cpp_class_get_type(areaMap)));
	uint8_t yes = 1; void *arguments[] = {level, &yes}; Object *node = component ? invoke(findMethod(areaMap, "GetLevelNode", "LevelData,Boolean"), component, arguments) : 0;
	Object *boxed = exists(node) ? call(node, "get_position") : 0; if (!boxed) return;
	Vector3 at = *(Vector3 *)il2cpp_object_unbox(boxed); char line[64];
	snprintf(line, sizeof line, "pin\t%d\t%d\n", (int)((at.x - mapCenter.x + mapHalfWidth) / mapHalfWidth * 5000), (int)((mapCenter.y + mapHalfHeight - at.y) / mapHalfHeight * 5000)); add(line);
}

static void sasquatch(void) {
	if (!gameModel) { gameModel = findClass("", "GameModel"); gameController = findClass("", "GameController"); database = findClass("", "Database"); }
	used = 0; text[0] = 0;
	if (!gameModel || !gameController || !database || !truth(callStatic(gameController, "get_IsLevelStarted"))) { _ipain_companion_text("waiting\n"); return; }
	// Loading the map takes a moment, so do nothing else then.
	uint32_t before = mapHandle; Object *instance = map(); if (mapHandle != before) return;
	uint64_t items = readItems();
	for (uint32_t i = 0; i < stackCount; i++) { add("item\t"); addNumber(stacks[i].count); add("\t"); addString(call(stacks[i].data, "get_Name")); add("\n"); }
	Class *currencies = findClass("", "CurrencyLibrary"); Object *coins = callStatic(currencies, "get_Coins");
	if (coins) { add("coins\t"); addNumber(integer(call(coins, "Get"), 0)); add("\n"); }
	Object *controller = callStatic(gameController, "get_instance"), *level = call(controller, "get_LevelData"); if (!exists(level)) level = 0;
	if (level) { add("place\t"); addString(call(level, "get_LevelName")); add("\n"); }
	if (instance) addPin(instance, level); else add("nomap\n");
	_ipain_companion_text(text);
	// One picture at a time, so the game doesn't stutter
	if (items != drawnItems) { drawnItems = items; if (stackCount) { drawItems(); return; } }
	if (instance && level != drawnLevel) {
		drawnLevel = level; setActive(instance, 1); int32_t height = (int32_t)(MAP_WIDTH * mapHalfHeight / mapHalfWidth); if (height > 1600) height = 1600;
		Object *pixels = draw(mapCenter, mapHalfHeight, MAP_WIDTH, height); setActive(instance, 0);
		if (pixels) _ipain_companion_image(IMAGE_MAP, MAP_WIDTH, height, elements(pixels));
	}
}

// Called between two frames on the main thread.
__attribute__((visibility("default"))) void _ipain_companion_frame(void) { if (load()) sasquatch(); }
