#ifndef INPUTSIM_H
#define INPUTSIM_H

#include <stdint.h>

#if defined(_WIN32)
#define INPUTSIM_CALL __cdecl
#else
#define INPUTSIM_CALL
#endif
#define INPUTSIM_POST_REQUESTED UINT32_C(6)

#define INPUTSIM_SCAN_CODE     UINT32_C(1)
#define INPUTSIM_VIRTUAL_KEY   UINT32_C(2)
#define INPUTSIM_MOUSE_BUTTON  UINT32_C(3)
#define INPUTSIM_EXTENDED      UINT32_C(1)

#define INPUTSIM_MOUSE_LEFT    UINT32_C(1)
#define INPUTSIM_MOUSE_RIGHT   UINT32_C(2)
#define INPUTSIM_MOUSE_MIDDLE  UINT32_C(3)
#define INPUTSIM_MOUSE_X1      UINT32_C(4)
#define INPUTSIM_MOUSE_X2      UINT32_C(5)

#define INPUTSIM_DOWN UINT32_C(1)
#define INPUTSIM_UP   UINT32_C(2)

#define INPUTSIM_INSERTED          UINT32_C(0)
#define INPUTSIM_INVALID_EVENT     UINT32_C(1)
#define INPUTSIM_UNSUPPORTED_EVENT UINT32_C(2)
#define INPUTSIM_NOT_INSERTED      UINT32_C(3)
#define INPUTSIM_RESOLVED          UINT32_C(4)
#define INPUTSIM_UNAVAILABLE       UINT32_C(5)

typedef struct inputsim_event_v1 {
    uint32_t kind;
    uint32_t code;
    uint32_t flags;
    uint32_t reserved;
} inputsim_event_v1;

typedef struct inputsim_character_v1 {
    inputsim_event_v1 key;
    inputsim_event_v1 modifiers[3];
    uint32_t modifier_count;
} inputsim_character_v1;

#ifdef __cplusplus
extern "C" {
#endif

uint32_t INPUTSIM_CALL resolve_key_v1(uint32_t virtual_key,
                              inputsim_event_v1 *output);
uint32_t INPUTSIM_CALL resolve_char_v1(uint32_t codepoint,
                               inputsim_character_v1 *output);
uint32_t INPUTSIM_CALL submit_v1(const inputsim_event_v1 *event,
                         uint32_t direction, uintptr_t source_tag);

#if defined(__APPLE__)
/* Mac-only: requests a post; does not guarantee receiver delivery. */
uint32_t post_macos_key_v1(uint32_t keycode, uint32_t direction, uintptr_t source_tag);
/* Unicode scalar transition, keycode 0, zero flags; caller owns matching release. */
uint32_t post_macos_unicode_v1(uint32_t scalar, uint32_t direction, uintptr_t source_tag);
/* Caps Lock query/set success: INPUTSIM_STATE_CONFIRMED (7). */
#define INPUTSIM_STATE_CONFIRMED UINT32_C(7)
uint32_t get_macos_caps_lock_v1(uint32_t *state);
uint32_t set_macos_caps_lock_v1(uint32_t state);
/* Failure stage: 0 success, 1 access, 2 service, 3 open, 4 write, 5 read, 6 mismatch.
 * Native status bits; zero also denotes an unattempted call (see stage).
 * No Caps values or input content. All pointers are call-scoped. */
typedef struct inputsim_caps_diagnostic_v1 {
    uint32_t stage;
    uint32_t open_status;
    uint32_t write_status;
    uint32_t read_status;
} inputsim_caps_diagnostic_v1;
uint32_t get_macos_caps_lock_v2(uint32_t *state, inputsim_caps_diagnostic_v1 *diagnostic);
uint32_t set_macos_caps_lock_v2(uint32_t state, inputsim_caps_diagnostic_v1 *diagnostic);
uint32_t post_macos_key_v3(uint32_t keycode, uint32_t direction, uint64_t flags, uintptr_t source_tag);
/* v2: flags are Shift/Control/Option/Command bits describing state after transition. */
uint32_t post_macos_key_v2(uint32_t keycode, uint32_t direction, uint64_t flags, uintptr_t source_tag);
#endif

#ifdef __cplusplus
}
#endif

#endif
