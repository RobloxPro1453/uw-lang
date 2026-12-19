# uw_kitrun

Staging copy of the kit (never writes the kit), runs the `process_*` steps one by one with Python 2.7 `-B -E -s`, parses output, export copy. Rust port of `py/kitrun.py`.

Kit-run cache: `build` reuses the previous staging delta and outputs when every input is unchanged (kit content hash, overlay content hash, kept variable/quick-string lists, flags, staging/kit/overlay paths, Python executable identity and reported version, tool version and the process environment). Entries live outside the project (`$UW_KITRUN_CACHE`, else `$UW_HOME/cache/kitrun`, else `%LOCALAPPDATA%/uw/cache/kitrun` on Windows / `$XDG_CACHE_HOME/uw/kitrun`), are written atomically (temp folder then rename, manifest last), and every stored file hash is verified on a hit; any doubt falls back to a full build. Disable it with `UW_NO_CACHE=1` or `CacheOptions { enabled: false, .. }` / `build_uncached` (the library side of a future `--no-cache` CLI flag). `build_with_cache` takes an explicit `CacheOptions`; `UW_TIMINGS=1` still prints per-phase timings.

Depends on: serde, serde_json, sha2.

Contract status: direction only, not frozen (frozen after D2 + D3; see docs/ARCHITECTURE.md).
