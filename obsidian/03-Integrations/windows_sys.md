---
tags: [integration]
---

# windows_sys

> `windows-sys` is Microsoft's crate of raw Win32 declarations for Rust: plain functions, constants and structs with no wrappers.

## What it does

`windows-sys` is Microsoft's crate of raw Win32 declarations for Rust: plain functions, constants and structs with no wrappers. CodeLore uses it for the few things only Windows can do, which GPUI or the standard library do not: hiding and showing the app's window, efficiency mode, the tray icon's window, console Ctrl+C, the dark menu mode, encrypting secrets with the Data Protection API (DPAPI), and ending a hung backend's process.

## Used for

Imported by 3 source files. Main users:

- [[Secret Module]] — imports `Win32::Foundation::LocalFree`, `Win32::Security::Cryptography::CRYPTPROTECT_UI_FORBIDDEN`, `Win32::Security::Cryptography::CRYPT_INTEGER_BLOB`, `Win32::Security::Cryptography::CryptProtectData` and 1 more
- [[Win32 Module (cl-client)]] — imports `Win32::Foundation::CloseHandle`, `Win32::Foundation::HANDLE`, `Win32::Foundation::WAIT_OBJECT_0`, `Win32::System::Threading::OpenProcess` and 7 more
- [[Win32 Module]] — imports `Wdk::System::SystemServices::RtlGetVersion`, `Win32::Foundation::HWND`, `Win32::Foundation::LPARAM`, `Win32::Foundation::LRESULT` and 52 more

## Configuration

- `crates/cl-client/Cargo.toml` — declares the dependency: version `0.101.0`, locked `0.101.0`, features `Win32_Foundation`, `Win32_System_Threading`
- `crates/cl-core/Cargo.toml` — declares the dependency: version `0.101.0`, locked `0.101.0`, features `Win32_Security_Cryptography`
- `crates/cl-vault/Cargo.toml` — declares the dependency: version `0.101.0`, locked `0.101.0`, features `Win32_Foundation`, `Win32_Security`, `Win32_System_Memory`
- `crates/codelore-app/Cargo.toml` — declares the dependency: version `0.101`, locked `0.101.0`, features `Wdk_System_SystemServices`, `Win32_Foundation`, `Win32_Graphics_Gdi`, `Win32_System_Console`, `Win32_System_LibraryLoader`, `Win32_System_SystemInformation`, `Win32_System_Threading`, `Win32_UI_WindowsAndMessaging`

## Wire-up

Each use sits in a module that allows `unsafe` and says why each call is sound in a `SAFETY` comment.

- [[Win32 Module]] in the app holds every Win32 call of the app. The workspace's other `unsafe` code lives elsewhere only where noted below. It also uses the separate `windows` crate for COM (the Start Menu shortcut).
- [[Win32 Module (cl-client)]] opens a process by id, checks that its program file has the expected name, ends it and waits up to five seconds.
- [[Secret Module]] has a `platform` module that calls `CryptProtectData` and `CryptUnprotectData` and frees the result with `LocalFree`. Other systems get a stub that refuses.

The app, `cl-client` and `cl-core` each declare the dependency in their own manifest with only the features they need.

## Auth mode

No sign-in and no network. The calls run in the user's own session. The secret store ties encrypted text to the signed-in Windows user and machine through DPAPI, with a fixed entropy string that is not a key. No secret value is kept in the code.

## Gotchas

- The crate is Windows-only here: the app's dependency sits under `cfg(windows)`, and in `cl-core` the secret code is compiled only on Windows. Elsewhere secrets cannot be saved and come from an environment variable.
- A feature missing from a manifest is a compile error in the code that needs it, so add the feature with the call.
- `windows-sys` and `windows` are different crates; the app uses both, and GPUI brings its own older copy, so the build holds two versions.
- A secret saved by another user or on another machine does not decrypt; the error says so.
- `end_process_of` ends a process only when its program file name matches, ignoring case, so a reused process id does not kill another program.
- Unsafe code belongs in these modules only; the workspace warns on `unsafe` elsewhere.

## See also

- [[_index]]
