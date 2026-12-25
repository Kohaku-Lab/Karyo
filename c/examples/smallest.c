/* The smallest agent in C: a model, one tool, one message. The answers are written down before. */
#include <stdio.h>

#include "karyo.h"
#include "karyo_pack.h"

/* One input: its type, and one number under `name`. */
static void begin(karyo_bytes *to, size_t fields, const char *type, const char *name, uint64_t no) {
    karyo_put_map(to, fields), karyo_put_str(to, "type"), karyo_put_str(to, type);
    karyo_put_str(to, name), karyo_put_uint(to, no);
}

int main(void) {
    karyo *one;
    karyo_bytes in = {0};
    int asked = 0, status = karyo_open(NULL, 0, &one);
    karyo_put_list(&in, 1), karyo_put_map(&in, 2);
    karyo_put_str(&in, "type"), karyo_put_str(&in, "event");
    karyo_put_str(&in, "content"), karyo_put_str(&in, "How is the fern?");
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
                if (asked++ == 0) {
                    begin(&in, 3, "model_called", "request", request);
                    karyo_put_str(&in, "call"), karyo_put_map(&in, 3);
                    karyo_put_str(&in, "id"), karyo_put_str(&in, "a");
                    karyo_put_str(&in, "name"), karyo_put_str(&in, "look");
                    karyo_put_str(&in, "args"), karyo_put_str(&in, "fern");
                } else {
                    begin(&in, 3, "model_said", "request", request);
                    karyo_put_str(&in, "text"), karyo_put_str(&in, "It is dry.");
                    puts("model: It is dry.");
                }
                begin(&in, 2, "model_done", "request", request);
            } else if (karyo_is(type, "may_call")) {
                karyo_value call = karyo_field(want, "call");
                karyo_put_list(&in, 1);
                begin(&in, 3, "call_decided", "question", karyo_uint(karyo_field(want, "question")));
                karyo_put_str(&in, "decision"), karyo_put_map(&in, 1);
                karyo_put_str(&in, "run"), karyo_put_map(&in, 2);
                karyo_put_str(&in, "name"), karyo_put_value(&in, karyo_field(call, "name"));
                karyo_put_str(&in, "args"), karyo_put_value(&in, karyo_field(call, "args"));
            } else if (karyo_is(type, "call_tool")) {
                puts("look at the fern");
                karyo_put_list(&in, 1);
                begin(&in, 3, "tool_result", "call", karyo_uint(karyo_field(want, "call")));
                karyo_put_str(&in, "content"), karyo_put_str(&in, "dry");
            } else if (karyo_is(type, "turn_over")) {
                puts("the turn is over");
            }
        }
    }
    if (status != KARYO_OK) puts(karyo_error(one));
    free(in.at);
    karyo_free(one);
    return status;
}
