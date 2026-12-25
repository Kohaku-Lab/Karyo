/* All courses through the C door: the file of `python courses/pack.py courses FILE`. Then the same
 * messages damaged. With a number behind the file, that many turns are measured. */
#include <stdio.h>
#include <time.h>

#include "karyo.h"
#include "karyo_pack.h"

static uint8_t *part(FILE *file, size_t *length) {
    uint8_t head[4];
    if (fread(head, 1, 4, file) != 4) exit(3);
    *length = head[0] | head[1] << 8 | head[2] << 16 | (size_t)head[3] << 24;
    uint8_t *bytes = (uint8_t *)malloc(*length + 1);
    if (bytes == NULL || fread(bytes, 1, *length, file) != *length) exit(3);
    return bytes;
}

/* A message with some other bytes in it is taken or refused, by one that was opened with it and by
 * one that takes it as a step. Returns how often something else came of it. */
static int damaged(const uint8_t *good, size_t length, uint32_t *dice) {
    int faults = 0;
    uint8_t *bytes = (uint8_t *)malloc(length + 1);
    if (bytes == NULL) exit(3);
    for (int i = 0; i < 100; i++) {
        memcpy(bytes, good, length);
        for (int n = 0; n < 1 + i % 4 && length > 0; n++) {
            *dice = *dice * 1103515245u + 12345u;
            bytes[(*dice >> 8) % length] = (uint8_t)(i % 3 ? *dice >> 24 : 0xc1 + (*dice >> 24) % 31);
        }
        karyo *one, *other;
        size_t some = i % 5 ? length : (*dice >> 4) % (length + 1);
        int opened = karyo_open(bytes, some, &one);
        karyo_open(NULL, 0, &other);
        int stepped = karyo_step(other, bytes, some);
        faults += opened > KARYO_UNREADABLE || stepped > KARYO_UNREADABLE;
        faults += karyo_look(other) != KARYO_OK;
        karyo_free(one);
        karyo_free(other);
    }
    free(bytes);
    return faults;
}

static void put_event(karyo_bytes *in) {
    karyo_put_list(in, 1), karyo_put_map(in, 2);
    karyo_put_str(in, "type"), karyo_put_str(in, "event");
    karyo_put_str(in, "content"), karyo_put_str(in, "Hello");
}

/* Turns of one word, each with a conversation of its own, and what a step costs. */
static void measure(long turns) {
    long steps = 0;
    clock_t begin = clock();
    for (long i = 0; i < turns; i++) {
        karyo *one;
        karyo_bytes in = {0};
        karyo_open(NULL, 0, &one);
        put_event(&in);
        karyo_step(one, in.at, in.length);
        for (int piece = 0; piece < 100; piece++) {
            in.length = 0;
            karyo_put_list(&in, 1), karyo_put_map(&in, 3);
            karyo_put_str(&in, "type"), karyo_put_str(&in, "model_said");
            karyo_put_str(&in, "request"), karyo_put_uint(&in, 1);
            karyo_put_str(&in, "content"), karyo_put_str(&in, "a word ");
            karyo_step(one, in.at, in.length);
            steps++;
        }
        free(in.at);
        karyo_free(one);
    }
    double seconds = (double)(clock() - begin) / CLOCKS_PER_SEC;
    printf("%.2f microseconds for a piece of text\n", seconds * 1e6 / (double)steps);
}

int main(int count, char **words) {
    if (count < 2) return 2;
    FILE *file = fopen(words[1], "rb");
    if (file == NULL) return 2;
    karyo *one = NULL;
    int letter, steps = 0, faults = 0, broken = 0;
    uint32_t dice = 7;
    while ((letter = fgetc(file)) != EOF) {
        size_t in_length, expected_length, length;
        int expected_status = fgetc(file), expected_at = fgetc(file), status;
        uint8_t *in = part(file, &in_length), *expected = part(file, &expected_length);
        switch (letter) {
        case 'o':
            karyo_free(one);
            status = karyo_open(in, in_length, &one);
            break;
        case 's': status = karyo_start(one, in, in_length); break;
        case 't': status = karyo_step(one, in, in_length); break;
        default: status = karyo_look(one);
        }
        const uint8_t *out = karyo_out(one, &length);
        int same = length == expected_length && (length == 0 || memcmp(out, expected, length) == 0);
        int at = karyo_error_at(one) < 0 ? 255 : (int)karyo_error_at(one);
        if (status != expected_status || at != expected_at || !same || (status != 0) != (*karyo_error(one) != 0)) {
            printf("step %d: status %d, not %d; %s\n", steps, status, expected_status, karyo_error(one));
            faults++;
        }
        broken += damaged(in, in_length, &dice);
        free(in);
        free(expected);
        steps++;
    }
    fclose(file);
    karyo_free(one);
    karyo_free(NULL);
    printf("%d steps, %d faults, format %u\n", steps, faults, (unsigned)karyo_format());
    printf("%d damaged messages, %d faults\n", steps * 100, broken);
    if (count > 2) measure(atol(words[2]));
    return faults > 0 || broken > 0 || steps < 100;
}
