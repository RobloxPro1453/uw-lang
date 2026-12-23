#!/usr/bin/env python3
"""Generate every editor asset from the compiler's one vocabulary source.

The source is `uw words --editor-json` (crates/uw_cli/src/words.rs): the closed parser contract
(`kit-meta/core/words.toml`, kept equal to parse.rs by uw_core's word_contract test), the kit
vocabulary's subjects/reference kinds, `kit-meta/easy/constants.json` and the compiler's embedded
std sources (`crates/uw_core/std/*.uw`).  Nothing in this script lists a keyword, type, constant
or std function by hand; change the compiler or kit, then run this script.

Outputs (all deterministic, LF newlines, UTF-8):
  editors/vscode/syntaxes/uw.tmLanguage.json
  editors/zed/languages/uw/highlights.scm
  editors/zed/languages/uw/brackets.scm
  editors/zed/languages/uw/indents.scm   (from editors/tree-sitter-uw/queries/indents.scm)
  editors/zed/languages/uw/outline.scm   (from editors/tree-sitter-uw/queries/outline.scm)
  studio/src/generated/uwTokens.json

The UI calibration table (`crates/uw_sim/data/ui_calibration.json`) is read from the
`ui_dx_*`, `ui_w1_*` and `ui_h1_*` constants (plus `screen_w`, `screen_h`, `px_aspect`,
`text_color`) of `crates/uw_core/std/ui.uw` — the single source of the measured overlay
shifts and size-1 widths (STD_UI_TASARIM §7). It needs no `uw` binary.

Run:
  python tools/gen_editor_assets.py            # locate target/debug/uw(.exe), UW_BIN or uw on PATH
  python tools/gen_editor_assets.py --uw PATH  # use a specific uw binary
  python tools/gen_editor_assets.py --check    # verify committed outputs; non-zero + "üreteci çalıştır"
  python tools/gen_editor_assets.py --calibration-only [--check]
                                               # write (or check) only the UI calibration JSON
"""
import argparse
import json
import math
import os
import re
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

# Keep Turkish messages valid UTF-8 even when Windows redirects stdout/stderr to a pipe.
for _stream in (sys.stdout, sys.stderr):
    if hasattr(_stream, "reconfigure"):
        _stream.reconfigure(encoding="utf-8")

ROOT = Path(__file__).resolve().parent.parent
GENERATOR = "tools/gen_editor_assets.py"

# Output paths relative to the repository root.
VSCODE_GRAMMAR = "editors/vscode/syntaxes/uw.tmLanguage.json"
ZED_DIR = "editors/zed/languages/uw"
ZED_HIGHLIGHTS = ZED_DIR + "/highlights.scm"
ZED_BRACKETS = ZED_DIR + "/brackets.scm"
ZED_INDENTS = ZED_DIR + "/indents.scm"
ZED_OUTLINE = ZED_DIR + "/outline.scm"
STUDIO_TOKENS = "studio/src/generated/uwTokens.json"
UI_CALIBRATION = "crates/uw_sim/data/ui_calibration.json"
STUDIO_UI_CALIBRATION = "studio/src/generated/uiCalibration.json"
# Every output that is derived from `std/ui.uw` alone (no `uw` binary needed).
CALIBRATION_OUTPUTS = (UI_CALIBRATION, STUDIO_UI_CALIBRATION)
STD_UI_SOURCE = "crates/uw_core/std/ui.uw"
TS_QUERIES_DIR = "editors/tree-sitter-uw/queries"
TS_INDENTS = TS_QUERIES_DIR + "/indents.scm"
TS_OUTLINE = TS_QUERIES_DIR + "/outline.scm"


def find_uw(explicit=None):
    if explicit:
        return explicit
    env = os.environ.get("UW_BIN")
    if env:
        return env
    names = ["uw.exe", "uw"] if os.name == "nt" else ["uw", "uw.exe"]
    for name in names:
        candidate = ROOT / "target" / "debug" / name
        if candidate.is_file():
            return str(candidate)
    found = shutil.which("uw")
    if found:
        return found
    raise SystemExit("uw bulunamadı: target/debug/uw.exe yok; --uw PATH ya da UW_BIN verin")


def load_vocabulary(uw_bin):
    env = dict(os.environ)
    env["UW_NO_SELF_UPDATE"] = "1"
    proc = subprocess.run(
        [uw_bin, "words", "--editor-json"],
        capture_output=True,
        text=True,
        encoding="utf-8",
        env=env,
    )
    if proc.returncode != 0:
        raise SystemExit(
            f"`{uw_bin} words --editor-json` başarısız (çıkış {proc.returncode}):\n{proc.stderr}"
        )
    try:
        vocab = json.loads(proc.stdout)
    except json.JSONDecodeError as error:
        raise SystemExit(f"uw words --editor-json geçerli JSON değil: {error}")
    required = [
        "keywords", "keyword_details", "types", "units", "literals", "operators",
        "kinds", "constants", "std_modules", "std", "std_details", "text_keywords", "record_kinds",
        "pascal_keywords", "pascal_kinds",
    ]
    missing = [key for key in required if key not in vocab]
    if missing:
        raise SystemExit(f"uw words --editor-json alanları eksik: {missing}")
    for key in ["keywords", "types", "units", "literals", "operators", "kinds", "constants", "std"]:
        if not vocab[key]:
            raise SystemExit(f"uw words --editor-json `{key}` listesi boş")
    if "override" not in vocab["keywords"] or "fn" not in vocab["keywords"]:
        raise SystemExit("uw words --editor-json kapalı kelime sözleşmesini (override, fn) taşımıyor")
    return vocab


def unique_sorted(words):
    return sorted(set(words))


def alternation(words):
    return "|".join(unique_sorted(words))


def keyword_groups(vocab):
    """Split the parser contract into syntax groups by the role words.toml records."""
    details = vocab["keyword_details"]
    literals = [entry["name"] for entry in details if entry.get("role") == "literal"]
    operators = [entry["name"] for entry in details if entry.get("role") == "expr"]
    keywords = [
        entry["name"] for entry in details
        if entry.get("role") not in ("literal", "expr")
    ]
    # Fall back to the compiler's own role-derived lists if keyword_details is ever absent.
    return {
        "literals": unique_sorted(literals or vocab.get("literals", [])),
        "operators": unique_sorted(operators or vocab.get("operators", [])),
        # The words of a `uw new <mod>` project's text, minus the ones that are operators above.
        "keywords": unique_sorted(
            (keywords or vocab["keywords"])
            + [word for word in vocab["text_keywords"] if word not in vocab["operators"] and word not in vocab["literals"]]
        ),
    }


# --------------------------------------------------------------------------- VS Code TextMate grammar

def vscode_grammar(vocab):
    groups = keyword_groups(vocab)
    keywords = alternation(groups["keywords"] + vocab["pascal_keywords"])
    operators = alternation(groups["operators"])
    literals = alternation(groups["literals"])
    units = alternation(vocab["units"])
    kinds = alternation(unique_sorted(list(vocab["types"]) + list(vocab["kinds"])))
    kinds_pattern = r"\b(?:" + kinds + r")\b(?=\s*[.:\[]|\s*\)|\s*\{|\s*$)"
    return {
        "name": "UW",
        "scopeName": "source.uw",
        "patterns": [
            {"include": "#comments"},
            {"include": "#colors"},
            {"include": "#strings"},
            {"include": "#declarations"},
            {"include": "#keywords"},
            {"include": "#units"},
            {"include": "#fields"},
            {"include": "#kinds"},
            {"include": "#globals"},
            {"include": "#locals"},
            {"include": "#constants"},
            {"include": "#numbers"},
            {"include": "#names"},
            {"include": "#operators"},
            {"include": "#punctuation"},
        ],
        "repository": {
            "comments": {
                "patterns": [
                    {"name": "comment.line.double-slash.uw", "match": r"//.*$"},
                    {"name": "comment.block.uw", "begin": r"/\*", "end": r"\*/"},
                    {
                        "name": "comment.line.number-sign.uw",
                        "match": r"(?<!\w)#(?![0-9A-Fa-f]{6}\b).*$",
                    },
                ]
            },
            "colors": {
                "patterns": [
                    {"name": "constant.other.color.uw", "match": r"#[0-9A-Fa-f]{6}\b"}
                ]
            },
            "strings": {
                "patterns": [
                    {
                        "name": f"string.quoted.{name}.uw",
                        "begin": quote,
                        "end": quote,
                        "patterns": [
                            {"name": "constant.character.escape.uw", "match": escape},
                            {
                                "name": "meta.interpolation.uw",
                                "begin": r"\{",
                                "end": r"\}",
                                "beginCaptures": {
                                    "0": {"name": "punctuation.section.interpolation.begin.uw"}
                                },
                                "endCaptures": {
                                    "0": {"name": "punctuation.section.interpolation.end.uw"}
                                },
                                "patterns": [
                                    {"include": "#kinds"},
                                    {"include": "#numbers"},
                                    {"include": "#names"},
                                    {"include": "#operators"},
                                ],
                            },
                        ],
                    }
                    # `'...'` is the Pascal text's; `''` in it is one quote
                    for name, quote, escape in [("double", '["“”]', r"\\."), ("single", "'", "''")]
                ]
            },
            "declarations": {
                "patterns": [
                    {
                        # The same in Pascal: `troop NordFootman;`, `string Yes := 'Yes.';`.
                        "match": r"^(" + alternation(vocab["pascal_kinds"]) + r")(?:\s+(&?[A-Za-z0-9_]+))?(?=\s*(?:;|:=|when\b))",
                        "captures": {
                            "1": {"name": "storage.type.record.uw"},
                            "2": {"name": "entity.name.function.record.uw"},
                        },
                    },
                    {
                        "match": r"^(procedure|function)\s+(&?[A-Za-z0-9_]+)",
                        "captures": {
                            "1": {"name": "keyword.declaration.function.uw"},
                            "2": {"name": "entity.name.function.uw"},
                        },
                    },
                    {
                        # A record of a `uw new <mod>` project: `troop nord_footman {`.
                        "match": r"^(" + alternation(vocab["record_kinds"]) + r")\s+([A-Za-z0-9_]+)(?=\s*(?:[({\"]|->))",
                        "captures": {
                            "1": {"name": "storage.type.record.uw"},
                            "2": {"name": "entity.name.function.record.uw"},
                        },
                    },
                    {
                        "match": r"\b(override)\s+(script|menu|dialog|trigger|simple_trigger)\.([A-Za-z_][A-Za-z0-9_]*(?:\.[A-Za-z_][A-Za-z0-9_]*)*)",
                        "captures": {
                            "1": {"name": "keyword.control.override.uw"},
                            "2": {"name": "storage.type.override.uw"},
                            "3": {"name": "entity.name.function.override.uw"},
                        },
                    },
                    {
                        "match": r"\b(override)\s+(script|menu|dialog|trigger|simple_trigger)\s+([A-Za-z_][A-Za-z0-9_]*)",
                        "captures": {
                            "1": {"name": "keyword.control.override.uw"},
                            "2": {"name": "storage.type.override.uw"},
                            "3": {"name": "entity.name.function.override.uw"},
                        },
                    },
                    {
                        "match": r"\b(on)\s+(game)\.([A-Za-z_][A-Za-z0-9_]*)",
                        "captures": {
                            "1": {"name": "keyword.control.uw"},
                            "2": {"name": "support.type.uw"},
                            "3": {"name": "entity.name.function.event.uw"},
                        },
                    },
                    {
                        "match": r"\b(on)\s+([A-Za-z_][A-Za-z0-9_]*)\.([A-Za-z_][A-Za-z0-9_]*)",
                        "captures": {
                            "1": {"name": "keyword.control.uw"},
                            "2": {"name": "support.type.uw"},
                            "3": {"name": "entity.name.function.event.uw"},
                        },
                    },
                    {
                        "match": r"\b(on)\s+([A-Za-z_][A-Za-z0-9_]*)\b(?!\s*\.)",
                        "captures": {
                            "1": {"name": "keyword.control.uw"},
                            "2": {"name": "entity.name.function.event.uw"},
                        },
                    },
                    {
                        "match": r"\b(?:(inline)\s+)?(fn)\s+([A-Za-z_][A-Za-z0-9_]*)",
                        "captures": {
                            "1": {"name": "storage.modifier.uw"},
                            "2": {"name": "keyword.declaration.function.uw"},
                            "3": {"name": "entity.name.function.uw"},
                        },
                    },
                    {
                        "match": r"\b(class)\s+([A-Za-z_][A-Za-z0-9_]*)",
                        "captures": {
                            "1": {"name": "keyword.declaration.class.uw"},
                            "2": {"name": "entity.name.type.class.uw"},
                        },
                    },
                    {
                        "match": r"\b(import)\s+([A-Za-z_][A-Za-z0-9_./]*)(?:\s+(as)\s+([A-Za-z_][A-Za-z0-9_]*))?",
                        "captures": {
                            "1": {"name": "keyword.control.import.uw"},
                            "2": {"name": "entity.name.namespace.uw"},
                            "3": {"name": "keyword.control.uw"},
                            "4": {"name": "entity.name.namespace.uw"},
                        },
                    },
                    {
                        "match": r"\b(wait)\s+([A-Za-z_][A-Za-z0-9_]*(?:\.[A-Za-z_][A-Za-z0-9_]*)*)(?=\s*\()",
                        "captures": {
                            "1": {"name": "keyword.control.uw"},
                            "2": {"name": "entity.name.function.event.uw"},
                        },
                    },
                    {
                        "match": r"\b(screen)\s+([A-Za-z_][A-Za-z0-9_]*)",
                        "captures": {
                            "1": {"name": "keyword.declaration.uw"},
                            "2": {"name": "entity.name.type.uw"},
                        },
                    },
                    {
                        "match": r"\b(const|var|let)\s+([A-Za-z_][A-Za-z0-9_]*(?:\.[A-Za-z_][A-Za-z0-9_]*)?)",
                        "captures": {
                            "1": {"name": "storage.type.uw"},
                            "2": {"name": "variable.other.declaration.uw"},
                        },
                    },
                    {
                        "name": "support.function.native.uw",
                        "match": r"(?<![\w.])native(?=\s*\()",
                    },
                    {
                        "match": r"(->)\s*(number|text|bool)\b",
                        "captures": {
                            "1": {"name": "keyword.operator.arrow.uw"},
                            "2": {"name": "support.type.uw"},
                        },
                    },
                ]
            },
            "keywords": {
                "patterns": [
                    # the parts of a `screen`, at the start of their line
                    {"name": "keyword.control.uw", "match": r"^\s*(?:label|button|link|image|portrait|slider|number|bar|checkbox|choice|edit|list)\b(?=\s+[\w'\"])"},
                    {"name": "keyword.control.uw", "match": r"\b(?:" + keywords + r")\b"},
                ]
            },
            "units": {
                "patterns": [{"name": "keyword.other.unit.uw", "match": r"\b(?:" + units + r")\b"}]
            },
            "kinds": {
                "patterns": [{"name": "support.type.uw", "match": kinds_pattern}]
            },
            "fields": {
                "patterns": [
                    {
                        # `  name := 'Praven';`
                        "name": "entity.other.attribute-name.uw",
                        "match": r"^\s+&?[A-Za-z_][A-Za-z0-9_]*(?=\s*:=)",
                    },
                    {
                        # `    value 6`, `    flags [...]`: a word with its value right after it.
                        "name": "entity.other.attribute-name.uw",
                        "match": r"^\s+[A-Za-z_][A-Za-z0-9_]*(?=\s+(?:[\"\[{A-Za-z0-9_]|-[0-9]))",
                    }
                ]
            },
            "globals": {
                "name": "variable.other.global.uw",
                "match": r"\$[A-Za-z0-9_]+",
            },
            "locals": {
                "name": "variable.other.local.uw",
                "match": r"(?<![A-Za-z0-9_)])\:[A-Za-z_][A-Za-z0-9_]*",
            },
            "constants": {
                "patterns": [
                    {"name": "constant.language.uw", "match": r"\b(?:" + literals + r")\b"},
                    {"name": "constant.other.uw", "match": r"\b[A-Z][A-Z0-9_]{1,}\b"},
                    # a thing of the game: `Praven`
                    {"name": "support.constant.uw", "match": r"\b[A-Z][A-Za-z0-9_]*\b(?!\s*\()"},
                ]
            },
            "numbers": {
                "patterns": [
                    {"name": "constant.numeric.hex.uw", "match": r"\b0x[0-9A-Fa-f]+\b"},
                    {"name": "constant.numeric.percent.uw", "match": r"\b[0-9]+(?:\.[0-9]+)?%"},
                    {"name": "constant.numeric.decimal.uw", "match": r"\b[0-9]+\.[0-9]+\b"},
                    {"name": "constant.numeric.integer.uw", "match": r"\b[0-9]+\b"},
                ]
            },
            "names": {
                "patterns": [
                    {
                        "name": "entity.name.function.uw",
                        "match": r"\b[A-Za-z_][A-Za-z0-9_]*(?:#[0-9]+)?(?=\s*\()",
                    },
                    {
                        "name": "variable.other.object.uw",
                        "match": r"\b[A-Za-z_][A-Za-z0-9_]*(?:#[0-9]+)?(?:\.[A-Za-z_][A-Za-z0-9_]*(?:#[0-9]+)?)+\b",
                    },
                ]
            },
            "operators": {
                "patterns": [
                    {"name": "keyword.operator.arrow.uw", "match": r"->"},
                    {"name": "keyword.operator.word.uw", "match": r"\b(?:" + operators + r")\b"},
                    {"name": "keyword.operator.range.uw", "match": r"\.\."},
                    {
                        "name": "keyword.operator.uw",
                        "match": r":=|\+=|-=|\*=|/=|%=|==|!=|<=|>=|[-+*/%<>=!]",
                    },
                ]
            },
            "punctuation": {
                "patterns": [
                    {"name": "punctuation.section.block.uw", "match": r"[{}]"},
                    {"name": "punctuation.section.parens.uw", "match": r"[()]"},
                    {"name": "punctuation.section.brackets.uw", "match": r"[\[\]]"},
                    {"name": "punctuation.separator.uw", "match": r"[,;:]"},
                ]
            },
        },
    }


# --------------------------------------------------------------------------- Zed Tree-sitter queries

def any_of_identifier(capture, words, selector="identifier"):
    """A Tree-sitter query block matching any identifier token in `words` (Zed supports #any-of?)."""
    items = unique_sorted(words)
    lines = [f"(({selector}) @{capture}", f"  (#any-of? @{capture}"]
    per_line = 8
    for start in range(0, len(items), per_line):
        chunk = items[start:start + per_line]
        lines.append("    " + " ".join(json.dumps(item) for item in chunk))
    lines.append("  ))")
    return "\n".join(lines)


def zed_highlights(vocab):
    groups = keyword_groups(vocab)
    std_calls = sorted({entry.rsplit(".", 1)[-1] for entry in vocab["std"]})
    parts = [
        f"; UW syntax highlights — GENERATED by {GENERATOR} from `uw words --editor-json`.",
        "; Do not edit by hand: run `python tools/gen_editor_assets.py`.",
        "",
        "(comment) @comment",
        "(string) @string",
        "(number) @number",
        "(color) @constant",
        "(operator) @operator",
        "",
        "[",
        '  "{"',
        '  "}"',
        '  "("',
        '  ")"',
        '  "["',
        '  "]"',
        "] @punctuation.bracket",
        "",
        "[",
        '  ","',
        '  ":"',
        '  ";"',
        '  "."',
        "] @punctuation.delimiter",
        "",
        "(identifier) @variable",
        "",
        "; A `uw new <mod>` project: `troop nord_footman { name \"...\" }`.",
        "(interpolation) @variable.special",
        "(native_call name: (identifier) @function)",
        "(native_field name: (identifier) @property)",
        "(native_name name: (identifier) @constant)",
        "",
        "; Object kinds, language types and units (the compiler's own vocabulary).",
        any_of_identifier("type", vocab["kinds"]),
        "",
        any_of_identifier("type.builtin", vocab["types"]),
        "",
        any_of_identifier("constant.builtin", vocab["units"]),
        "",
        "; Literals, operator words and the closed parser keyword contract.",
        any_of_identifier("boolean", groups["literals"]),
        "",
        any_of_identifier("operator", groups["operators"]),
    ]
    keyword_words = unique_sorted(groups["keywords"] + vocab["pascal_keywords"])
    parts.append(
        "((identifier) @keyword\n"
        "  (#any-of? @keyword\n"
        + "\n".join(
            "    " + " ".join(json.dumps(item) for item in keyword_words[i:i + 8])
            for i in range(0, len(keyword_words), 8)
        )
        + "\n  ))"
    )
    parts += [
        "",
        "; A name that starts big: a thing of the game (`Praven`), a constant (`MAX_SPEED`).",
        '((identifier) @constant\n  (#match? @constant "^_*[A-Z]"))',
        "",
        "; Declarations: `on x.y`, `fn name`, `import path`, and calls.",
        "(fn_keyword) @keyword",
        "(import_keyword) @keyword",
        "(on_keyword) @keyword",
        "(function_declaration name: (identifier) @function)",
        "(event_declaration event: (dotted_name) @function)",
        "(import_statement path: (dotted_name) @namespace)",
        "(function_call name: (identifier) @function)",
        "(native_record kind: (identifier) @type)",
        "(native_record name: (_) @function)",
        "(pascal_game kind: (identifier) @type)",
        "(pascal_text kind: (identifier) @type)",
        "(pascal_text name: (_) @function)",
        "(pascal_talk name: (identifier) @function)",
        "(pascal_procedure name: (identifier) @function)",
        "(pascal_card name: (identifier) @function)",
        "(pascal_record name: (identifier) @type)",
        "(pascal_type name: (identifier) @type)",
        "(pascal_card body: (pascal_block (pascal_field name: (identifier) @property)))",
        "(native_record body: (pascal_block (pascal_field name: (identifier) @property)))",
        "(pascal_game body: (pascal_block (pascal_field name: (identifier) @property)))",
        "",
        "; Standard-library calls (`math.clamp`, `ui.panel`, ...): the name after the dot.",
        "((function_call name: (identifier) @function.builtin)\n"
        "  (#any-of? @function.builtin\n"
        + "\n".join(
            "    " + " ".join(json.dumps(item) for item in std_calls[i:i + 8])
            for i in range(0, len(std_calls), 8)
        )
        + "\n  ))",
        "",
    ]
    return "\n".join(parts)


def zed_brackets():
    return (
        f"; Brackets — GENERATED by {GENERATOR} from `uw words --editor-json`.\n"
        "; Run `python tools/gen_editor_assets.py` after editing the grammar.\n\n"
        '("[" @open\n  "]" @close)\n\n'
        '("{" @open\n  "}" @close)\n\n'
        '("(" @open\n  ")" @close)\n'
    )


def normalize_newlines(text):
    return text.replace("\r\n", "\n").replace("\r", "\n")


def read_query_source(rel, root=None):
    """Read a shared tree-sitter query as UTF-8 with LF newlines on every OS."""
    base = ROOT if root is None else Path(root)
    path = base / rel
    if not path.is_file():
        raise SystemExit(f"kaynak sorgu eksik: {rel} (Zed sorguları bu dosyadan üretilir)")
    try:
        text = path.read_text(encoding="utf-8-sig")
    except OSError as error:
        raise SystemExit(f"kaynak sorgu okunamadı: {rel}: {error}")
    text = normalize_newlines(text)
    if not text.strip():
        raise SystemExit(f"kaynak sorgu boş: {rel}")
    return text


def _skip_query_string(text, index):
    """Return the index just past the string literal starting at `index`."""
    i = index + 1
    n = len(text)
    while i < n:
        if text[i] == "\\":
            i += 2
            continue
        if text[i] == '"':
            return i + 1
        i += 1
    raise SystemExit("kaynak sorguda kapanmamış metin var")


def split_query_forms(text):
    """Split a query file into text/comment chunks and top-level pattern chunks."""
    chunks = []
    n = len(text)
    i = 0
    trivia_start = 0
    while i < n:
        ch = text[i]
        if ch == ";":
            while i < n and text[i] != "\n":
                i += 1
            continue
        if ch == '"':
            i = _skip_query_string(text, i)
            continue
        if ch in "([":
            if i > trivia_start:
                chunks.append(("text", text[trivia_start:i]))
            form_start = i
            depth = 0
            while i < n:
                c = text[i]
                if c == ";":
                    while i < n and text[i] != "\n":
                        i += 1
                    continue
                if c == '"':
                    i = _skip_query_string(text, i)
                    continue
                if c in "([":
                    depth += 1
                elif c in ")]":
                    depth -= 1
                    if depth == 0:
                        i += 1
                        break
                i += 1
            if depth != 0:
                raise SystemExit(f"kaynak sorguda dengesiz parantez: {text[form_start:form_start + 40]!r}")
            # Keep captures attached to the outermost pattern in the same chunk.
            while True:
                j = i
                while j < n and text[j] in " \t":
                    j += 1
                if j < n and text[j] == "@":
                    j += 1
                    while j < n and (text[j].isalnum() or text[j] in "_.-"):
                        j += 1
                    i = j
                else:
                    break
            chunks.append(("form", text[form_start:i]))
            trivia_start = i
            continue
        i += 1
    if trivia_start < n:
        chunks.append(("text", text[trivia_start:]))
    return chunks


def _query_root_end(form):
    """Index just past the outermost S-expression of a form chunk."""
    i = 0
    n = len(form)
    depth = 0
    while i < n:
        c = form[i]
        if c == ";":
            while i < n and form[i] != "\n":
                i += 1
            continue
        if c == '"':
            i = _skip_query_string(form, i)
            continue
        if c in "([":
            depth += 1
        elif c in ")]":
            depth -= 1
            if depth == 0:
                return i + 1
        i += 1
    raise SystemExit(f"kaynak sorgu biçimi çözülemedi: {form!r}")


# nvim-treesitter captures in the shared query -> Zed captures.
# On a nested delimiter/child, `begin`/`end` become `@start`/`@end` and the
# enclosing node gets `@indent`; on the pattern's root node, `begin` is `@indent`.
INDENT_NESTED_CAPTURES = {
    "@indent.begin": "@start",
    "@indent.end": "@end",
    "@indent.branch": "@outdent",
    "@indent.ignore": None,
}
INDENT_ROOT_CAPTURES = {
    "@indent.begin": "@indent",
    "@indent.end": "@end",
    "@indent.branch": "@outdent",
    "@indent.ignore": None,
}


def rewrite_indent_captures(text, mapping, nested):
    out = []
    i = 0
    n = len(text)
    saw_capture = False
    needs_root_indent = False
    while i < n:
        c = text[i]
        if c == ";":
            j = text.find("\n", i)
            if j == -1:
                j = n
            out.append(text[i:j])
            i = j
            continue
        if c == '"':
            j = _skip_query_string(text, i)
            out.append(text[i:j])
            i = j
            continue
        if c == "@":
            j = i + 1
            while j < n and (text[j].isalnum() or text[j] in "_.-"):
                j += 1
            name = text[i:j]
            if name.startswith("@indent"):
                if name not in mapping:
                    raise SystemExit(
                        f"bilinmeyen girinti yakalaması {name}; tools/gen_editor_assets.py eşlemesini güncelleyin"
                    )
                mapped = mapping[name]
                if mapped is None:
                    if out and out[-1] in " \t":
                        out.pop()
                else:
                    out.append(mapped)
                    saw_capture = True
                    if nested and name in ("@indent.begin", "@indent.end"):
                        needs_root_indent = True
            else:
                out.append(name)
                saw_capture = True
            i = j
            continue
        out.append(c)
        i += 1
    return "".join(out), saw_capture, needs_root_indent


def tidy_query_form(text):
    lines = [re.sub(r"[ \t]+$", "", line) for line in text.split("\n")]
    return re.sub(r"[ \t]+\)", ")", "\n".join(lines))


def zed_indents(root=None):
    source = read_query_source(TS_INDENTS, root)
    converted = []
    for kind, chunk in split_query_forms(source):
        if kind == "text":
            converted.append(chunk)
            continue
        root_end = _query_root_end(chunk)
        body, trailer = chunk[:root_end], chunk[root_end:]
        body_out, body_capture, nested_indent = rewrite_indent_captures(
            body, INDENT_NESTED_CAPTURES, nested=True
        )
        if nested_indent:
            body_out += " @indent"
        trailer_out, trailer_capture, _ = rewrite_indent_captures(
            trailer, INDENT_ROOT_CAPTURES, nested=False
        )
        if not (body_capture or trailer_capture or nested_indent):
            # The rule only captured @indent.ignore, which Zed does not define.
            converted.append("\n; Skipped one source rule: Zed has no indent-ignore capture.")
            continue
        converted.append(tidy_query_form(body_out + trailer_out))
    body = re.sub(r"\n{3,}", "\n\n", "".join(converted).strip("\n"))
    return (
        f"; Indentation — GENERATED by {GENERATOR} from {TS_INDENTS}.\n"
        "; Do not edit by hand: run `python tools/gen_editor_assets.py`.\n"
        "; Tree-sitter indent captures are adapted to Zed: begin/end become @start/@end on\n"
        "; the enclosing node @indent, and branch becomes @outdent.\n\n"
        + body
        + "\n"
    )


def zed_outline(root=None):
    source = read_query_source(TS_OUTLINE, root)
    body = re.sub(r"\n{3,}", "\n\n", source.strip("\n"))
    return (
        f"; Code outline — GENERATED by {GENERATOR} from {TS_OUTLINE}.\n"
        "; Do not edit by hand: run `python tools/gen_editor_assets.py`.\n\n"
        + body
        + "\n"
    )


# --------------------------------------------------------------------------- Studio tokens

def studio_tokens(vocab):
    return {
        "schema": 1,
        "source": "uw words --editor-json",
        "generator": GENERATOR,
        "keywords": unique_sorted(vocab["keywords"]),
        "types": unique_sorted(vocab["types"]),
        "units": unique_sorted(vocab["units"]),
        "kinds": unique_sorted(vocab["kinds"]),
        "literals": unique_sorted(vocab["literals"]),
        "operators": unique_sorted(vocab["operators"]),
        "constants": unique_sorted(vocab["constants"]),
        "std_modules": unique_sorted(vocab["std_modules"]),
        "std": unique_sorted(vocab["std"]),
    }


# --------------------------------------------------------------------------- UI calibration (STD_UI_TASARIM §7)

def ui_calibration(root=None):
    """Read the measured overlay calibration constants from `crates/uw_core/std/ui.uw`.

    The constants live in std/ui.uw only; the simulator and Studio read this JSON instead of
    repeating the numbers. Every `ui_dx_*`, `ui_w1_*` and `ui_h1_*` constant is exported under
    its suffix (`dx.slider`, `w1.text_box`, `h1.listbox`, ...), together with the screen-space
    constants `screen_w`, `screen_h`, `px_aspect` and `text_color`.
    """
    base = ROOT if root is None else Path(root)
    source = base / STD_UI_SOURCE
    try:
        text = source.read_text(encoding="utf-8")
    except OSError as error:
        raise SystemExit(f"{STD_UI_SOURCE} okunamadı: {error}")
    constants = {}
    for raw_line in text.splitlines():
        line = raw_line.split("//", 1)[0].strip()
        match = re.match(r"^const\s+([A-Za-z_][A-Za-z0-9_]*)\s*=\s*(\S+)", line)
        if not match:
            continue
        name, raw_value = match.groups()
        if name in constants:
            raise SystemExit(f"{STD_UI_SOURCE}: `{name}` sabiti iki kez tanımlanmış")
        constants[name] = raw_value

    def number(name, positive=False):
        if name not in constants:
            raise SystemExit(f"{STD_UI_SOURCE}: `{name}` sabiti eksik")
        try:
            value = float(constants[name])
        except ValueError:
            raise SystemExit(f"{STD_UI_SOURCE}: `{name}` sayı değil: {constants[name]!r}")
        if not math.isfinite(value):
            raise SystemExit(f"{STD_UI_SOURCE}: `{name}` sonlu bir sayı değil: {constants[name]!r}")
        if positive and value <= 0:
            raise SystemExit(f"{STD_UI_SOURCE}: `{name}` pozitif olmalı: {constants[name]!r}")
        return value

    screen_w = number("screen_w", positive=True)
    screen_h = number("screen_h", positive=True)
    px_aspect = number("px_aspect", positive=True)
    if "text_color" not in constants:
        raise SystemExit(f"{STD_UI_SOURCE}: `text_color` sabiti eksik")
    text_color = constants["text_color"]
    if not re.fullmatch(r"#[0-9A-Fa-f]{6}", text_color):
        raise SystemExit(f"{STD_UI_SOURCE}: `text_color` #RRGGBB biçiminde değil: {text_color!r}")

    groups = {"dx": {}, "w1": {}, "h1": {}}
    prefixes = (("ui_dx_", "dx"), ("ui_w1_", "w1"), ("ui_h1_", "h1"))
    for name, raw_value in constants.items():
        for prefix, group in prefixes:
            if not name.startswith(prefix):
                continue
            suffix = name[len(prefix):]
            if not suffix or not re.fullmatch(r"[A-Za-z0-9_]+", suffix):
                raise SystemExit(f"{STD_UI_SOURCE}: `{name}` sabit adı geçersiz")
            if suffix in groups[group]:
                raise SystemExit(f"{STD_UI_SOURCE}: `ui_{group}_{suffix}` iki kez tanımlanmış")
            try:
                value = float(raw_value)
            except ValueError:
                raise SystemExit(f"{STD_UI_SOURCE}: `{name}` sayı değil: {raw_value!r}")
            if not math.isfinite(value):
                raise SystemExit(f"{STD_UI_SOURCE}: `{name}` sonlu bir sayı değil: {raw_value!r}")
            if group in ("w1", "h1") and value <= 0:
                raise SystemExit(f"{STD_UI_SOURCE}: `{name}` pozitif olmalı: {raw_value!r}")
            groups[group][suffix] = value

    required = {
        "dx": ("slider", "text_box", "combo_button", "combo_label", "game_button"),
        "w1": ("slider", "text_box", "combo_button", "combo_label", "checkbox", "listbox"),
        "h1": ("checkbox", "listbox"),
    }
    for group, suffixes in required.items():
        missing = [f"ui_{group}_{suffix}" for suffix in suffixes if suffix not in groups[group]]
        if missing:
            raise SystemExit(f"{STD_UI_SOURCE}: kalibrasyon sabitleri eksik: {', '.join(missing)}")

    return {
        "schema": 1,
        "source": STD_UI_SOURCE,
        "generator": GENERATOR,
        "screen_w": screen_w,
        "screen_h": screen_h,
        "px_aspect": px_aspect,
        "text_color": text_color.upper(),
        "dx": {key: groups["dx"][key] for key in sorted(groups["dx"])},
        "w1": {key: groups["w1"][key] for key in sorted(groups["w1"])},
        "h1": {key: groups["h1"][key] for key in sorted(groups["h1"])},
    }


# --------------------------------------------------------------------------- outputs and check mode

def as_json(value):
    return json.dumps(value, indent=2, ensure_ascii=False) + "\n"


def build_outputs(vocab, root=None):
    return {
        VSCODE_GRAMMAR: as_json(vscode_grammar(vocab)),
        ZED_HIGHLIGHTS: zed_highlights(vocab),
        ZED_BRACKETS: zed_brackets(),
        ZED_INDENTS: zed_indents(root),
        ZED_OUTLINE: zed_outline(root),
        STUDIO_TOKENS: as_json(studio_tokens(vocab)),
        UI_CALIBRATION: as_json(ui_calibration(root)),
        STUDIO_UI_CALIBRATION: as_json(ui_calibration(root)),
    }


def write_file_atomic(path, text):
    """Write UTF-8 bytes with LF newlines atomically (temp file + replace)."""
    path.parent.mkdir(parents=True, exist_ok=True)
    data = text.encode("utf-8")
    fd, tmp_name = tempfile.mkstemp(prefix=path.name + ".", suffix=".tmp", dir=str(path.parent))
    try:
        with os.fdopen(fd, "wb") as handle:
            handle.write(data)
            handle.flush()
            os.fsync(handle.fileno())
        os.replace(tmp_name, path)
    except BaseException:
        try:
            os.unlink(tmp_name)
        except OSError:
            pass
        raise


def write_outputs(outputs, root=None):
    base = ROOT if root is None else Path(root)
    for rel, text in outputs.items():
        write_file_atomic(base / rel, text)
        print(f"yazıldı: {rel}")


def check_outputs(outputs, root=None):
    base = ROOT if root is None else Path(root)
    stale = []
    for rel, text in outputs.items():
        path = base / rel
        if not path.is_file():
            stale.append((rel, "eksik"))
            continue
        current = path.read_bytes()
        wanted = text.encode("utf-8")
        if current != wanted:
            stale.append((rel, "bayat"))
    if stale:
        for rel, reason in stale:
            print(f"{reason}: {rel}", file=sys.stderr)
        print(
            "Üretilmiş dosyalar kaynak sorgular / `uw words --editor-json` / `std/ui.uw` ile eşleşmiyor.\n"
            "Üreteci çalıştır: python tools/gen_editor_assets.py",
            file=sys.stderr,
        )
        return 1
    print(
        f"güncel: {len(outputs)} üretilmiş dosya kaynak sorgular, `uw words --editor-json` "
        "ve `std/ui.uw` ile eşleşiyor"
    )
    return 0


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--check", action="store_true", help="üretilen dosyaları yeniden üretmeden doğrula")
    parser.add_argument("--uw", help="kullanılacak uw ikilisi (varsayılan: UW_BIN, target/debug/uw(.exe), PATH)")
    parser.add_argument(
        "--calibration-only",
        action="store_true",
        help="yalnız std/ui.uw kalibrasyon JSON'unu yaz ya da (--check ile) doğrula; diğer dosyalara dokunma",
    )
    args = parser.parse_args()
    if args.calibration_only:
        calibration_json = as_json(ui_calibration())
        outputs = {rel: calibration_json for rel in CALIBRATION_OUTPUTS}
        # `--check --calibration-only` with an optional `--uw` stays binary-free: the calibration
        # JSON is built from std/ui.uw alone.
        if args.check:
            return check_outputs(outputs)
        write_outputs(outputs)
        return 0
    uw_bin = find_uw(args.uw)
    vocab = load_vocabulary(uw_bin)
    outputs = build_outputs(vocab)
    if args.check:
        return check_outputs(outputs)
    write_outputs(outputs)
    return 0


if __name__ == "__main__":
    sys.exit(main())
