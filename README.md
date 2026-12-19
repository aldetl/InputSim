# InputSim

InputSim is a native input-submission library written in Rust. Its Windows DLL resolves and submits keyboard/left mouse transitions through Win32 `SendInput`. Its bounded Mac dylib requests tagged native key transitions through Quartz, with a separate versioned C entry point.

Applications can use the DLL from C, C++, Rust, or another language with compatible foreign-function support. [TypingVE](https://github.com/aldetl/TypingVE) uses InputSim as its input-simulation component; InputSim can be built independently of Typing.

## Current scope

- Resolve Windows virtual keys using the foreground application's keyboard layout, including extended keys and left/right modifier identities.
- Resolve a character to a single key and its required Ctrl, Alt, and Shift modifiers when that layout can represent it.
- Submit one key or left mouse button down/up transition per call.
- Attach a caller-supplied, pointer-sized source tag to each submission.
- Return a result for each resolution or submission so the caller can account for partial sequences and failed releases.

The Windows implementation targets x86 (32-bit) and x64 (64-bit). The Mac development backend targets Apple Silicon/macOS 26.4. Linux is not implemented. Pointer movement, scrolling, right/middle/extra mouse button submission, keyboard interception, shortcut mapping, and automatic text sequencing are outside the current implementation. The additional mouse button constants in the header are reserved interface values; submitting those buttons returns `INPUTSIM_UNSUPPORTED_EVENT`.

## macOS development backend

The Mac posting interface defines
`post_macos_key_v1(keycode, direction, source_tag)`. Codes 0..127 are native Quartz
keyboard identities; direction is DOWN=1 or UP=2. `INPUTSIM_POST_REQUESTED=6`
means Quartz posting was invoked, with no insertion or receiver-delivery guarantee.
Invalid input returns 1, unsupported native code returns 2, source/event creation
failure returns 3, and unavailable posting access returns 5. The backend never prompts.
The caller owns sequencing, physical modifier reconciliation and release accounting.
v1 posts explicit zero flags. The additive
`post_macos_key_v2(keycode, direction, flags, source_tag)` accepts Shift/Control/
Option/Command bits 17..20 and emits flagsChanged for modifier identities.
The caller supplies modifier state after each transition, owns held-key cleanup,
and preserves physical modifiers. Other flag bits return INVALID_EVENT before
native work. Both versions remain stateless; neither has a character or mouse API. The header also declares the additive v3 flags, Unicode-scalar posting, Caps Lock state and diagnostic entry points. See [include/inputsim.h](include/inputsim.h) for their current declarations.

On an Apple Silicon Mac with a provisioned Rust toolchain and dependencies:

```sh
cargo test --locked --offline
cargo build --locked --offline --target aarch64-apple-darwin
```

The dylib is `target/aarch64-apple-darwin/debug/libinputsim.dylib`. TypingVE builds
it into its own generated target directory, bundles it inside the app, and signs
it with the containing development bundle. The public header compiles as C/C++ on
Mac. Windows exports, layouts and result meanings remain unchanged.

A separate native receiver in TypingVE validates actual tagged delivery and caret
movement when its process has posting permission. Compilation and POST_REQUESTED
alone do not establish receiver delivery. Windows runtime, hardware/layout and
public distribution checks remain separate.

## Build

### Windows x64 (64-bit)

For an x64 development build, use Windows with:

- A Rust `x86_64-pc-windows-msvc` host toolchain, including `rustfmt` and `clippy` for validation.
- Visual Studio or Build Tools with the MSVC C++ x64 tools and a Windows SDK.
- PowerShell for the validation launcher.

Run these commands from the repository root. Fetching provisions the locked dependencies; the build itself runs offline.

```powershell
cargo fetch --locked
cargo build --release --locked --offline
```

The DLL is written to `target/release/inputsim.dll`. Its public declarations are in [include/inputsim.h](include/inputsim.h). The client process and DLL must have matching architectures.

The default development build uses the Rust toolchain's default C runtime linkage. It does not establish a portable, clean-machine deployment package. Typing's packaging process builds its own matched InputSim DLL with static C runtime linkage and checks native dependencies.

### Windows x86 (32-bit)

For Windows 7 compatibility, the x86 build uses Rust's dedicated `i686-win7-windows-msvc` target, the pinned `nightly-2026-04-15` toolchain, and a rebuilt standard library. From the repository root:

```powershell
rustup toolchain install nightly-2026-04-15 --profile minimal --component rust-src
cargo +nightly-2026-04-15 build --release --locked --target i686-win7-windows-msvc -Z build-std=std,panic_unwind
```

These setup/build commands may download toolchain components and dependencies. The DLL is written to `target/i686-win7-windows-msvc/release/inputsim.dll`. Building the ordinary i686 Windows target does not establish Windows 7 compatibility. The standalone C validation launcher below is currently x64-only.

## Use the DLL

Load an `inputsim.dll` matching your application's architecture and resolve the functions declared in [inputsim.h](include/inputsim.h). [tools/windows_validate.c](tools/windows_validate.c) provides a working C loader and receiver.

| Function | Purpose | Success result |
| --- | --- | --- |
| `resolve_key_v1(virtual_key, output)` | Resolve a Windows virtual key to a native key identity without emitting input. | `INPUTSIM_RESOLVED` |
| `resolve_char_v1(codepoint, output)` | Resolve a Unicode scalar to a key and all required modifiers without emitting input. | `INPUTSIM_RESOLVED` |
| `submit_v1(event, direction, source_tag)` | Submit one resolved key or supported mouse button transition. | `INPUTSIM_INSERTED` |

Resolve a key, check the result, and submit down and up using the same saved event and source tag. Check every submission: an inserted down needs a matching successful up, even if focus or keyboard layout changes. InputSim does not track held keys, retry failed transitions, or release them automatically. The caller owns sequencing, cancellation, and cleanup.

For characters, the caller also coordinates the returned Ctrl/Alt/Shift modifiers and Caps Lock state. Character plans assume Caps Lock is off and exactly those modifiers are active. Unsupported mappings, including dead-key sequences and supplementary characters, are rejected. Before Windows 10 version 1607, stateless mapping checks provide weaker verification for unusual custom layouts and shifted dead keys.

`INPUTSIM_INSERTED` means insertion into the Windows input stream; it does not guarantee delivery to the intended application. Use the header's structures and result constants unchanged, pass valid aligned pointers, and keep the DLL loaded while calls are active. Source tags are pointer-sized; mouse hooks may expose only their low 32 bits.

## Validation

On an x64 MSVC host with the prerequisites and cached dependencies above, choose one validation mode:

```powershell
.\tools\validate_windows.ps1 -BuildOnly
.\tools\validate_windows.ps1
.\tools\validate_windows.ps1 -ReceiverOnly
```

- `-BuildOnly` checks formatting, unit tests, Clippy, the release build, C/C++ compatibility, DLL exports, and foreground-layout resolution. It needs an available Windows desktop but does not run live input delivery.
- With no switch, validation also runs live delivery checks on an isolated test desktop.
- `-ReceiverOnly` runs live checks with a dedicated receiver on the current desktop when desktop switching is unavailable.

Run live checks from an interactive Windows terminal with physical modifier keys and mouse buttons released. The tests restore test-owned foreground/pointer changes, and setup or delivery failures fail validation. Live results are written to `target/windows-validation.log`.

Windows 11 x64 is the available verification environment. Both x86 and x64 Rust tests have been checked there; the standalone receiver tool is x64-only. Actual Windows 7 SP1/Windows 10 x86 execution, clean-machine deployment, and isolated-desktop execution remain unverified in the recorded results.

## License

InputSim is licensed under the **Apache License, Version 2.0**. See [LICENSE](LICENSE) for the full terms. Its dependencies retain their respective licenses.
