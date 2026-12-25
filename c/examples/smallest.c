/* The smallest agent in C: a model, one tool, one message. The answers are written down before. */
#include <stdio.h>

#include "karyo.h"
#include "karyo_pack.h"

/* ---- Packing: one function for each input that this host sends. ---- */

static void put_text(karyo_bytes *to, const char *name, const char *text) {
    karyo_put_str(to, name), karyo_put_str(to, text);
}

/* The beginning of an input: how many fields it has, its type, and the number it is about. */
static void put_input(karyo_bytes *to, size_t fields, const char *type, const char *name, uint64_t no) {
    karyo_put_map(to, fields), put_text(to, "type", type);
    karyo_put_str(to, name), karyo_put_uint(to, no);
}

static void put_event(karyo_bytes *to, const char *content) {
    karyo_put_map(to, 2), put_text(to, "type", "event"), put_text(to, "content", content);
}

static void put_said(karyo_bytes *to, uint64_t request, const char *content) {
    put_input(to, 3, "model_said", "request", request), put_text(to, "content", content);
}

static void put_result(karyo_bytes *to, uint64_t call, const char *content) {
    put_input(to, 3, "tool_result", "call", call), put_text(to, "content", content);
}

static void put_called(karyo_bytes *to, uint64_t request, const char *id, const char *name, const char *args) {
    put_input(to, 3, "model_called", "request", request);
    karyo_put_str(to, "tool_call"), karyo_put_map(to, 3);
    put_text(to, "id", id), put_text(to, "name", name), put_text(to, "args", args);
}

static void put_yes(karyo_bytes *to, uint64_t question) {
    put_input(to, 3, "call_decided", "question", question);
    karyo_put_str(to, "decision"), karyo_put_map(to, 1);
    karyo_put_str(to, "run"), karyo_put_map(to, 0);
}

/* ---- The host. ---- */

int main(void) {
    karyo *one;
    karyo_bytes in = {0};
    int asked = 0, status = karyo_open(NULL, 0, &one);
    karyo_put_list(&in, 1), put_event(&in, "How is the fern?");
    while (status == KARYO_OK && in.length > 0) {
        status = karyo_step(one, in.at, in.length);
        in.length = 0;
        size_t length;
        karyo_value want, out = {karyo_out(one, &length), NULL};
        out.end = out.at + length;
        for (size_t left = karyo_items(out, &want); left > 0; left--, want = karyo_behind(want)) {
            karyo_value type = karyo_field(want, "type");
            if (karyo_is(type, "ask_model")) {
                uint64_t request = karyo_uint(karyo_field(want, "request"));
                karyo_put_list(&in, 2);
                if (asked++ == 0) put_called(&in, request, "a", "look", "fern");
                else put_said(&in, request, "It is dry.");
                put_input(&in, 2, "model_done", "request", request);
            } else if (karyo_is(type, "may_call")) {
                karyo_put_list(&in, 1), put_yes(&in, karyo_uint(karyo_field(want, "question")));
            } else if (karyo_is(type, "call_tool")) {
                puts("look at the fern");
                karyo_put_list(&in, 1), put_result(&in, karyo_uint(karyo_field(want, "call")), "dry");
            } else if (karyo_is(type, "turn_over")) {
                puts("It is dry. The turn is over.");
            }
        }
    }
    if (status != KARYO_OK) puts(karyo_error(one));
    free(in.at);
    karyo_free(one);
    return status;
}
