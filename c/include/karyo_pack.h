/* As much MessagePack as a host of Karyo needs, for programs that have no library for it.
 *
 * Writing: a karyo_bytes that begins as {0}. When memory runs out, `at` is NULL from then on.
 * Reading: a karyo_value is a place in bytes that belong to somebody else, such as karyo_out.
 * What does not fit reads as nothing: 0, false, or a karyo_value whose `at` is NULL.
 */
#ifndef KARYO_PACK_H
#define KARYO_PACK_H

#include <stddef.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>

/* ---- writing ---- */

typedef struct {
    uint8_t *at;
    size_t length, room;
    int failed;
} karyo_bytes;

static inline void karyo_put(karyo_bytes *to, const void *bytes, size_t length) {
    if (!to->failed && to->room - to->length < length) {
        size_t room = (to->length + length) * 2 + 64;
        uint8_t *more = (uint8_t *)realloc(to->at, room);
        if (more == NULL) {
            free(to->at);
            to->at = NULL;
            to->length = 0;
            to->failed = 1;
        } else {
            to->at = more;
            to->room = room;
        }
    }
    if (!to->failed && length > 0) {
        memcpy(to->at + to->length, bytes, length);
        to->length += length;
    }
}

/* A mark, and a number behind it in `size` bytes, the largest first. */
static inline void karyo_put_mark(karyo_bytes *to, uint8_t mark, uint64_t number, int size) {
    uint8_t bytes[9];
    bytes[0] = mark;
    for (int i = 0; i < size; i++) bytes[1 + i] = (uint8_t)(number >> (8 * (size - 1 - i)));
    karyo_put(to, bytes, 1 + (size_t)size);
}

static inline void karyo_put_nil(karyo_bytes *to) { karyo_put_mark(to, 0xc0, 0, 0); }

static inline void karyo_put_bool(karyo_bytes *to, int value) {
    karyo_put_mark(to, value ? 0xc3 : 0xc2, 0, 0);
}

static inline void karyo_put_uint(karyo_bytes *to, uint64_t value) {
    if (value < 0x80) karyo_put_mark(to, (uint8_t)value, 0, 0);
    else if (value < 0x100) karyo_put_mark(to, 0xcc, value, 1);
    else if (value < 0x10000) karyo_put_mark(to, 0xcd, value, 2);
    else if (value < 0x100000000) karyo_put_mark(to, 0xce, value, 4);
    else karyo_put_mark(to, 0xcf, value, 8);
}

static inline void karyo_put_text(karyo_bytes *to, const char *text, size_t length) {
    if (length < 32) karyo_put_mark(to, (uint8_t)(0xa0 + length), 0, 0);
    else if (length < 0x100) karyo_put_mark(to, 0xd9, length, 1);
    else if (length < 0x10000) karyo_put_mark(to, 0xda, length, 2);
    else karyo_put_mark(to, 0xdb, length, 4);
    karyo_put(to, text, length);
}

static inline void karyo_put_str(karyo_bytes *to, const char *text) {
    karyo_put_text(to, text, strlen(text));
}

static inline void karyo_put_bin(karyo_bytes *to, const uint8_t *bytes, size_t length) {
    if (length < 0x100) karyo_put_mark(to, 0xc4, length, 1);
    else if (length < 0x10000) karyo_put_mark(to, 0xc5, length, 2);
    else karyo_put_mark(to, 0xc6, length, 4);
    karyo_put(to, bytes, length);
}

/* `count` values follow. */
static inline void karyo_put_list(karyo_bytes *to, size_t count) {
    if (count < 16) karyo_put_mark(to, (uint8_t)(0x90 + count), 0, 0);
    else if (count < 0x10000) karyo_put_mark(to, 0xdc, count, 2);
    else karyo_put_mark(to, 0xdd, count, 4);
}

/* `count` pairs of a name and a value follow. */
static inline void karyo_put_map(karyo_bytes *to, size_t count) {
    if (count < 16) karyo_put_mark(to, (uint8_t)(0x80 + count), 0, 0);
    else if (count < 0x10000) karyo_put_mark(to, 0xde, count, 2);
    else karyo_put_mark(to, 0xdf, count, 4);
}

/* ---- reading ---- */

typedef struct {
    const uint8_t *at, *end;
} karyo_value;

/* What a value is: nil, bool, uint, int, float, text, bin, list or map. */
typedef enum {
    KARYO_NOTHING, KARYO_NIL, KARYO_BOOL, KARYO_UINT, KARYO_INT, KARYO_FLOAT,
    KARYO_TEXT, KARYO_BIN, KARYO_LIST, KARYO_MAP
} karyo_kind;

typedef struct {
    karyo_kind kind;
    /* The number, or the length of a text, bin, list or map. A float has its bits. */
    uint64_t number;
    /* Behind the mark: the bytes of a text, or the first item. */
    karyo_value rest;
} karyo_head;

static inline karyo_head karyo_look_at(karyo_value value) {
    karyo_head head = {KARYO_NOTHING, 0, {NULL, NULL}};
    if (value.at == NULL || value.at >= value.end) return head;
    uint8_t mark = *value.at;
    const uint8_t *at = value.at + 1;
    karyo_kind kind = KARYO_NOTHING;
    int size = 0;
    if (mark < 0x80) kind = KARYO_UINT, head.number = mark;
    else if (mark < 0x90) kind = KARYO_MAP, head.number = mark & 15;
    else if (mark < 0xa0) kind = KARYO_LIST, head.number = mark & 15;
    else if (mark < 0xc0) kind = KARYO_TEXT, head.number = mark & 31;
    else if (mark == 0xc0) kind = KARYO_NIL;
    else if (mark == 0xc2 || mark == 0xc3) kind = KARYO_BOOL, head.number = mark & 1;
    else if (mark >= 0xc4 && mark <= 0xc6) kind = KARYO_BIN, size = 1 << (mark - 0xc4);
    else if (mark == 0xca || mark == 0xcb) kind = KARYO_FLOAT, size = mark == 0xca ? 4 : 8;
    else if (mark >= 0xcc && mark <= 0xcf) kind = KARYO_UINT, size = 1 << (mark - 0xcc);
    else if (mark >= 0xd0 && mark <= 0xd3) kind = KARYO_INT, size = 1 << (mark - 0xd0);
    else if (mark >= 0xd9 && mark <= 0xdb) kind = KARYO_TEXT, size = 1 << (mark - 0xd9);
    else if (mark == 0xdc || mark == 0xdd) kind = KARYO_LIST, size = mark == 0xdc ? 2 : 4;
    else if (mark == 0xde || mark == 0xdf) kind = KARYO_MAP, size = mark == 0xde ? 2 : 4;
    else if (mark >= 0xe0) kind = KARYO_INT, head.number = (uint64_t)(int64_t)(int8_t)mark;
    if (kind == KARYO_NOTHING || value.end - at < size) return head;
    for (int i = 0; i < size; i++) head.number = head.number << 8 | at[i];
    if (kind == KARYO_INT && size > 0 && size < 8 && at[0] & 0x80)
        head.number |= ~(uint64_t)0 << (8 * size);
    at += size;
    if ((kind == KARYO_TEXT || kind == KARYO_BIN) && (uint64_t)(value.end - at) < head.number)
        return head;
    head.kind = kind;
    head.rest.at = at;
    head.rest.end = value.end;
    return head;
}

/* The place behind this value. */
static inline karyo_value karyo_behind(karyo_value value) {
    karyo_value nothing = {NULL, NULL};
    for (uint64_t left = 1; left > 0; left--) {
        karyo_head head = karyo_look_at(value);
        if (head.kind == KARYO_NOTHING) return nothing;
        value = head.rest;
        if (head.kind == KARYO_TEXT || head.kind == KARYO_BIN) value.at += head.number;
        if (head.kind == KARYO_LIST) left += head.number;
        if (head.kind == KARYO_MAP) left += 2 * head.number;
    }
    return value;
}

static inline uint64_t karyo_uint(karyo_value value) {
    karyo_head head = karyo_look_at(value);
    return head.kind == KARYO_UINT ? head.number : 0;
}

static inline int karyo_bool(karyo_value value) {
    karyo_head head = karyo_look_at(value);
    return head.kind == KARYO_BOOL && head.number;
}

/* The text and its length. It does not end with a 0. */
static inline const char *karyo_text(karyo_value value, size_t *length) {
    karyo_head head = karyo_look_at(value);
    *length = head.kind == KARYO_TEXT ? (size_t)head.number : 0;
    return head.kind == KARYO_TEXT ? (const char *)head.rest.at : "";
}

static inline int karyo_is(karyo_value value, const char *text) {
    karyo_head head = karyo_look_at(value);
    size_t length = strlen(text);
    return head.kind == KARYO_TEXT && head.number == length &&
           memcmp(head.rest.at, text, length) == 0;
}

/* The field of a map with this name. */
static inline karyo_value karyo_field(karyo_value map, const char *name) {
    karyo_value nothing = {NULL, NULL};
    karyo_head head = karyo_look_at(map);
    if (head.kind != KARYO_MAP) return nothing;
    karyo_value at = head.rest;
    for (uint64_t i = 0; i < head.number && at.at != NULL; i++) {
        karyo_value value = karyo_behind(at);
        if (karyo_is(at, name)) return value;
        at = karyo_behind(value);
    }
    return nothing;
}

/* How many items a list has, and its first in `item`; karyo_behind(item) is the next. */
static inline size_t karyo_items(karyo_value list, karyo_value *item) {
    karyo_head head = karyo_look_at(list);
    *item = head.rest;
    return head.kind == KARYO_LIST ? (size_t)head.number : 0;
}

/* Put a value into other bytes as it is. */
static inline void karyo_put_value(karyo_bytes *to, karyo_value value) {
    karyo_value behind = karyo_behind(value);
    if (behind.at == NULL) karyo_put_nil(to);
    else karyo_put(to, value.at, (size_t)(behind.at - value.at));
}

#endif
