//! Stateless Quartz posting. A requested post is not evidence of delivery.
use std::ffi::c_void;

type Native = *mut c_void;
const INVALID: u32 = 1;
const UNSUPPORTED: u32 = 2;
const NOT_POSTED: u32 = 3;
const UNAVAILABLE: u32 = 5;
pub const POST_REQUESTED: u32 = 6;

#[link(name = "CoreGraphics", kind = "framework")]
extern "C" {
    fn CGPreflightPostEventAccess() -> bool;
    fn CGEventSourceCreate(state: i32) -> Native;
    fn CGEventCreateKeyboardEvent(source: Native, code: u16, down: bool) -> Native;
    fn CGEventSetFlags(event: Native, flags: u64);
    fn CGEventKeyboardSetUnicodeString(event: Native, length: usize, units: *const u16);
    fn CGEventSetType(event: Native, kind: u32);
    fn CGEventSetIntegerValueField(event: Native, field: u32, value: i64);
    fn CGEventPost(location: u32, event: Native);
}
#[link(name = "CoreFoundation", kind = "framework")]
extern "C" {
    fn CFRelease(object: Native);
}

fn post_with(
    code: u32,
    direction: u32,
    tag: usize,
    ready: impl FnOnce() -> bool,
    post: impl FnOnce(u16, bool, usize) -> bool,
) -> u32 {
    if code > u16::MAX as u32 || !matches!(direction, 1 | 2) {
        return INVALID;
    }
    if code > 127 {
        return UNSUPPORTED;
    }
    if !ready() {
        return UNAVAILABLE;
    }
    if post(code as u16, direction == 1, tag) {
        POST_REQUESTED
    } else {
        NOT_POSTED
    }
}

fn post_native(code: u16, down: bool, tag: usize) -> bool {
    post_native_flags(code, down, 0, tag, false)
}

fn post_native_flags(code: u16, down: bool, flags: u64, tag: usize, modifier_events: bool) -> bool {
    // SAFETY: The handles below are created/used/released within this call; no caller pointers.
    unsafe {
        let source = CGEventSourceCreate(-1); // kCGEventSourceStatePrivate
        if source.is_null() {
            return false;
        }
        let event = CGEventCreateKeyboardEvent(source, code, down);
        if event.is_null() {
            CFRelease(source);
            return false;
        }
        CGEventSetFlags(event, flags);
        if modifier_events && matches!(code, 54 | 55 | 56 | 58 | 59 | 60 | 61 | 62) {
            CGEventSetType(event, 12); // flagsChanged, with caller-supplied state after transition
        }
        CGEventSetIntegerValueField(event, 42, tag as i64); // eventSourceUserData
        CGEventPost(1, event); // kCGSessionEventTap
        CFRelease(event);
        CFRelease(source);
        true
    }
}

/// Request one Quartz key transition. Returns POST_REQUESTED (6) after calling
/// CGEventPost, without asserting insertion or receiver delivery.
#[no_mangle]
pub extern "C" fn post_macos_key_v1(code: u32, direction: u32, source_tag: usize) -> u32 {
    post_with(
        code,
        direction,
        source_tag,
        || unsafe { CGPreflightPostEventAccess() },
        post_native,
    )
}

/// Additive stateless flagged posting. Flags describe modifier state after this
/// transition. Only Shift/Control/Option/Command are accepted; v1 is unchanged.
#[no_mangle]
pub extern "C" fn post_macos_key_v2(
    code: u32,
    direction: u32,
    flags: u64,
    source_tag: usize,
) -> u32 {
    post_flags_with(
        code,
        direction,
        flags,
        source_tag,
        || unsafe { CGPreflightPostEventAccess() },
        |c, d, f, t| post_native_flags(c, d, f, t, true),
    )
}
fn post_flags_with(
    code: u32,
    direction: u32,
    flags: u64,
    tag: usize,
    ready: impl FnOnce() -> bool,
    post: impl FnOnce(u16, bool, u64, usize) -> bool,
) -> u32 {
    if flags & !(0xf << 17) != 0 {
        return INVALID;
    }
    post_with(code, direction, tag, ready, |c, d, t| post(c, d, flags, t))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn malformed_and_unsupported_values_never_reach_native_calls() {
        for (code, direction, result) in [
            (65536, 1, INVALID),
            (0, 0, INVALID),
            (123, 3, INVALID),
            (128, 1, UNSUPPORTED),
        ] {
            assert_eq!(
                post_with(
                    code,
                    direction,
                    0,
                    || panic!("readiness called"),
                    |_, _, _| panic!("posted")
                ),
                result
            );
        }
    }
    #[test]
    fn denial_and_creation_failure_do_not_claim_posting() {
        assert_eq!(
            post_with(123, 1, 0, || false, |_, _, _| panic!("posted")),
            UNAVAILABLE
        );
        assert_eq!(post_with(123, 1, 0, || true, |_, _, _| false), NOT_POSTED);
    }
    #[test]
    fn preserves_native_identity_direction_and_full_tag() {
        let tag = 0x1234_5678_9abc_def0usize;
        for (code, direction) in [(0, 1), (123, 2), (127, 1)] {
            assert_eq!(
                post_with(
                    code,
                    direction,
                    tag,
                    || true,
                    |c, d, t| {
                        assert_eq!((c, d, t), (code as u16, direction == 1, tag));
                        true
                    }
                ),
                POST_REQUESTED
            );
        }
    }
}

#[cfg(test)]
mod flagged_tests {
    use super::*;
    #[test]
    fn flags_validate_before_native_work_and_preserve_all_fields() {
        assert_eq!(
            post_flags_with(
                123,
                1,
                1,
                0,
                || panic!("ready"),
                |_, _, _, _| panic!("post")
            ),
            INVALID
        );
        for flags in [0, 1 << 17, 1 << 18, 1 << 19, 1 << 20, 0xf << 17] {
            assert_eq!(
                post_flags_with(
                    56,
                    2,
                    flags,
                    usize::MAX,
                    || true,
                    |c, d, f, t| {
                        assert_eq!((c, d, f, t), (56, false, flags, usize::MAX));
                        true
                    }
                ),
                POST_REQUESTED
            );
        }
        assert_eq!(
            post_flags_with(123, 1, 0, 0, || false, |_, _, _, _| panic!("post")),
            UNAVAILABLE
        );
        assert_eq!(
            post_flags_with(123, 1, 0, 0, || true, |_, _, _, _| false),
            NOT_POSTED
        );
    }
}

/// v3 additionally accepts the native capitalization flag; earlier ABIs are unchanged.
#[no_mangle]
pub extern "C" fn post_macos_key_v3(
    code: u32,
    direction: u32,
    flags: u64,
    source_tag: usize,
) -> u32 {
    if flags & !(0x1f << 16) != 0 {
        return INVALID;
    }
    post_with(
        code,
        direction,
        source_tag,
        || unsafe { CGPreflightPostEventAccess() },
        |c, d, t| post_native_flags(c, d, flags, t, true),
    )
}

#[link(name = "IOKit", kind = "framework")]
extern "C" {
    fn IOServiceMatching(name: *const std::ffi::c_char) -> Native;
    fn IOServiceGetMatchingService(port: u32, matching: Native) -> u32;
    fn IOServiceOpen(service: u32, task: u32, kind: u32, connection: *mut u32) -> i32;
    fn IOServiceClose(connection: u32) -> i32;
    fn IOObjectRelease(object: u32) -> i32;
    fn IOHIDGetModifierLockState(connection: u32, selector: i32, state: *mut bool) -> i32;
    fn IOHIDSetModifierLockState(connection: u32, selector: i32, state: bool) -> i32;
}
extern "C" {
    static mach_task_self_: u32;
}
const STATE_CONFIRMED: u32 = 7;
#[repr(C)]
#[derive(Default, Clone, Copy, Debug, PartialEq)]
pub struct CapsDiagnostic {
    stage: u32,
    open_status: u32,
    write_status: u32,
    read_status: u32,
}
fn caps_result(
    set: Option<bool>,
    state: bool,
    diagnostic: &mut CapsDiagnostic,
) -> Result<bool, u32> {
    diagnostic.stage = if diagnostic.write_status != 0 {
        4
    } else if diagnostic.read_status != 0 {
        5
    } else if set.is_some_and(|wanted| wanted != state) {
        6
    } else {
        0
    };
    if diagnostic.stage == 0 {
        Ok(state)
    } else {
        Err(NOT_POSTED)
    }
}
fn caps_state(set: Option<bool>, diagnostic: &mut CapsDiagnostic) -> Result<bool, u32> {
    unsafe {
        if !CGPreflightPostEventAccess() {
            diagnostic.stage = 1;
            return Err(UNAVAILABLE);
        }
        let service = IOServiceGetMatchingService(0, IOServiceMatching(c"IOHIDSystem".as_ptr()));
        if service == 0 {
            diagnostic.stage = 2;
            return Err(NOT_POSTED);
        }
        let mut connection = 0;
        let opened = IOServiceOpen(service, mach_task_self_, 1, &mut connection);
        IOObjectRelease(service);
        diagnostic.open_status = opened as u32;
        if opened != 0 {
            diagnostic.stage = 3;
            return Err(NOT_POSTED);
        }
        let mut state = false;
        let changed = set.map_or(0, |state| IOHIDSetModifierLockState(connection, 1, state));
        let read = IOHIDGetModifierLockState(connection, 1, &mut state);
        IOServiceClose(connection);
        diagnostic.write_status = changed as u32;
        diagnostic.read_status = read as u32;
        caps_result(set, state, diagnostic)
    }
}
/// Read the native capitalization state. No pointer is retained.
///
/// # Safety
/// The caller must supply a null pointer or a valid writable uint32_t pointer.
#[no_mangle]
pub unsafe extern "C" fn get_macos_caps_lock_v1(output: *mut u32) -> u32 {
    if output.is_null() {
        return INVALID;
    }
    match caps_state(None, &mut CapsDiagnostic::default()) {
        Ok(state) => {
            *output = state as u32;
            STATE_CONFIRMED
        }
        Err(result) => result,
    }
}
#[no_mangle]
pub extern "C" fn set_macos_caps_lock_v1(state: u32) -> u32 {
    if state > 1 {
        return INVALID;
    }
    match caps_state(Some(state != 0), &mut CapsDiagnostic::default()) {
        Ok(_) => STATE_CONFIRMED,
        Err(result) => result,
    }
}

/// Query Caps state with native failure details; no pointers are retained.
///
/// # Safety
/// Non-null pointers must address writable, nonoverlapping output storage.
#[no_mangle]
pub unsafe extern "C" fn get_macos_caps_lock_v2(
    output: *mut u32,
    diagnostic: *mut CapsDiagnostic,
) -> u32 {
    if output.is_null() || diagnostic.is_null() {
        return INVALID;
    }
    let mut detail = CapsDiagnostic::default();
    let result = caps_state(None, &mut detail);
    *diagnostic = detail;
    match result {
        Ok(state) => {
            *output = state as u32;
            STATE_CONFIRMED
        }
        Err(result) => result,
    }
}
/// Set Caps state with native failure details; no pointers are retained.
///
/// # Safety
/// A non-null diagnostic must address writable storage.
#[no_mangle]
pub unsafe extern "C" fn set_macos_caps_lock_v2(
    state: u32,
    diagnostic: *mut CapsDiagnostic,
) -> u32 {
    if state > 1 || diagnostic.is_null() {
        return INVALID;
    }
    let mut detail = CapsDiagnostic::default();
    let result = caps_state(Some(state != 0), &mut detail);
    *diagnostic = detail;
    match result {
        Ok(_) => STATE_CONFIRMED,
        Err(result) => result,
    }
}

#[cfg(test)]
mod caps_tests {
    use super::*;
    #[test]
    fn diagnostic_results_preserve_native_errors_and_distinguish_mismatch() {
        assert_eq!(std::mem::size_of::<CapsDiagnostic>(), 16);
        for (write, read, wanted, actual, stage) in [
            (0, 0, None, true, 0),
            (0, 0, Some(false), false, 0),
            (0xe00002e2, 0, Some(false), false, 4),
            (0xe00002e2, 0xe00002d8, Some(false), false, 4),
            (0, 0xe00002d8, None, false, 5),
            (0, 0, Some(true), false, 6),
        ] {
            let mut d = CapsDiagnostic {
                write_status: write,
                read_status: read,
                ..Default::default()
            };
            assert_eq!(caps_result(wanted, actual, &mut d).is_ok(), stage == 0);
            assert_eq!(d.stage, stage);
            assert_eq!((d.write_status, d.read_status), (write, read));
        }
        unsafe {
            let mut d = CapsDiagnostic::default();
            assert_eq!(
                get_macos_caps_lock_v2(std::ptr::null_mut(), &mut d),
                INVALID
            );
            assert_eq!(set_macos_caps_lock_v2(2, &mut d), INVALID);
            assert_eq!(set_macos_caps_lock_v2(0, std::ptr::null_mut()), INVALID);
        }
    }
    #[test]
    fn invalid_caps_requests_do_not_touch_native_state() {
        assert_eq!(
            unsafe { get_macos_caps_lock_v1(std::ptr::null_mut()) },
            INVALID
        );
        assert_eq!(set_macos_caps_lock_v1(2), INVALID);
        assert_eq!(set_macos_caps_lock_v1(u32::MAX), INVALID);
        assert_eq!(post_macos_key_v3(123, 1, 1 << 23, 0), INVALID);
        assert_eq!(
            post_flags_with(
                123,
                1,
                1 << 16,
                0,
                || panic!("native"),
                |_, _, _, _| panic!("native")
            ),
            INVALID
        );
    }
}

/// Request one Unicode scalar transition; the caller owns the matching release.
#[no_mangle]
pub extern "C" fn post_macos_unicode_v1(scalar: u32, direction: u32, source_tag: usize) -> u32 {
    unicode_with(
        scalar,
        direction,
        source_tag,
        || unsafe { CGPreflightPostEventAccess() },
        |character, down, tag| unsafe {
            let source = CGEventSourceCreate(-1);
            if source.is_null() {
                return false;
            }
            let event = CGEventCreateKeyboardEvent(source, 0, down);
            if event.is_null() {
                CFRelease(source);
                return false;
            }
            let mut buffer = [0; 2];
            let units = character.encode_utf16(&mut buffer);
            CGEventSetFlags(event, 0);
            CGEventKeyboardSetUnicodeString(event, units.len(), units.as_ptr());
            CGEventSetIntegerValueField(event, 42, tag as i64);
            CGEventPost(1, event);
            CFRelease(event);
            CFRelease(source);
            true
        },
    )
}
fn unicode_with(
    scalar: u32,
    direction: u32,
    tag: usize,
    ready: impl FnOnce() -> bool,
    post: impl FnOnce(char, bool, usize) -> bool,
) -> u32 {
    let Some(character) = char::from_u32(scalar) else {
        return INVALID;
    };
    if !matches!(direction, 1 | 2) {
        return INVALID;
    }
    if !ready() {
        return UNAVAILABLE;
    }
    if post(character, direction == 1, tag) {
        POST_REQUESTED
    } else {
        NOT_POSTED
    }
}
#[cfg(test)]
mod unicode_tests {
    use super::*;
    #[test]
    fn validates_before_native_work_and_reports_boundary_results() {
        for (scalar, direction) in [(0xd800, 1), (0x110000, 1), (65, 3)] {
            assert_eq!(
                unicode_with(
                    scalar,
                    direction,
                    0,
                    || panic!("ready"),
                    |_, _, _| panic!("post")
                ),
                INVALID
            );
        }
        assert_eq!(
            unicode_with(65, 1, 0, || false, |_, _, _| panic!("post")),
            UNAVAILABLE
        );
        assert_eq!(unicode_with(65, 1, 0, || true, |_, _, _| false), NOT_POSTED);
        for character in ['A', '午', '😀'] {
            for direction in [1, 2] {
                assert_eq!(
                    unicode_with(
                        character as u32,
                        direction,
                        usize::MAX,
                        || true,
                        |c, d, t| {
                            assert_eq!((c, d, t), (character, direction == 1, usize::MAX));
                            true
                        }
                    ),
                    POST_REQUESTED
                );
            }
        }
    }
}
