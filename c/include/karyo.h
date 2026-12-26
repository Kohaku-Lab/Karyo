/* Karyo, the kernel of an agent: what happened goes in, a list of what it wants done comes out.
 *
 * Everything that goes in and comes out is MessagePack; what the bytes hold is said in
 * https://github.com/Kohaku-Lab/Karyo/blob/main/docs/format.md
 * Nothing here waits, reads a clock or starts a thread. A karyo may move from one thread to
 * another, but only one may use it at a time. What the loop of a program has to do stands in
 * that page under "The loop".
 *
 * To link: -lkaryo_c, or karyo_c.dll.lib on Windows. The static library, libkaryo_c.a or
 * karyo_c.lib, needs besides: on Linux -lpthread -ldl -lm, on macOS nothing, on Windows ntdll.lib
 * userenv.lib ws2_32.lib dbghelp.lib synchronization.lib.
 */
#ifndef KARYO_H
#define KARYO_H

#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

typedef struct karyo karyo;

enum {
    KARYO_OK = 0,
    /* What the host reported cannot have happened. It has changed nothing; what stood before it
     * in the list holds, and karyo_out has the wants of that. Carry them out. */
    KARYO_MISUSE = 1,
    /* The bytes are not what they should be. Nothing of them was taken in. */
    KARYO_UNREADABLE = 2,
    /* A fault inside Karyo. This one can only be freed; open another from its rows. */
    KARYO_BROKEN = 3
};

/* The version of the format that this library speaks. */
uint32_t karyo_format(void);

/* Make one from a map of options, or from none with a length of 0. karyo_out then says where it
 * goes on. *made is set in any case and has to be freed; after a failure it only has the error. */
int karyo_open(const uint8_t *options, size_t length, karyo **made);

/* Make another agent in the session of `one`, which was opened with `rows`. The options are those
 * of karyo_open: a `name` that no open agent of the session has, and in `rows` what is kept by
 * now. While it opens, nothing else may use an agent of this session. Each is freed by itself. */
int karyo_open_beside(const karyo *one, const uint8_t *options, size_t length, karyo **made);

/* Go on with what was not done when the program ended. Once, right after karyo_open. `how` is a
 * map with `rerun` and `tags`, or none. karyo_out has the wants. */
int karyo_start(karyo *one, const uint8_t *how, size_t length);

/* Take in a list of what has happened, all of one moment. karyo_out has the wants. */
int karyo_step(karyo *one, const uint8_t *inputs, size_t length);

/* karyo_out has what is there now: the conversation, the open calls, what waits. */
int karyo_look(karyo *one);

/* What the last call has to say. It stands until the next call for this karyo. */
const uint8_t *karyo_out(const karyo *one, size_t *length);

/* Why the last call failed, for people; "" when it did not. It stands as long as karyo_out. */
const char *karyo_error(const karyo *one);

/* Which input of the last karyo_step that was, counted from 0; -1 when it is about none of them. */
ptrdiff_t karyo_error_at(const karyo *one);

/* NULL is allowed. */
void karyo_free(karyo *one);

#ifdef __cplusplus
}
#endif

#endif
