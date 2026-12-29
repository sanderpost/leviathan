# xattr 0.2.3 compatibility patch

Source: https://crates.io/crates/xattr/0.2.3 (MIT / Apache-2.0).

GPUI 0.2.2 pulls this version through `gpui_http_client` and `zed-async-tar`.
Linux and Android use `ENODATA` for a missing extended attribute. Recent libc
versions removed the deprecated `ENOATTR` alias, so this copy uses `ENODATA` on
those targets and preserves `ENOATTR` on macOS and BSD.

Only `src/sys/mod.rs` differs from upstream. Remove this patch when the GPUI
dependency chain uses a maintained xattr version.
