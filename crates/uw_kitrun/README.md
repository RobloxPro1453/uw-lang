# uw_kitrun

Staging copy of the kit (never writes the kit), runs the `process_*` steps one by one with Python 2.7 `-B -E -s`, parses output, export copy. Rust port of `py/kitrun.py`.

Depends on: serde, serde_json, sha2.

Contract status: direction only, not frozen (frozen after D2 + D3; see docs/ARCHITECTURE.md).
