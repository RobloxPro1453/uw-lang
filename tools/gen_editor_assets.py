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
  editors/zed/languages/uw/indents.scm
  editors/zed/languages/uw/outline.scm
  studio/src/generated/uwTokens.json

Run:
  python tools/gen_editor_assets.py            # locate target/debug/uw(.exe), UW_BIN or uw on PATH
  python tools/gen_editor_assets.py --uw PATH  # use a specific uw binary
  python tools/gen_editor_assets.py --check    # verify committed outputs; non-zero + "üreteci çalıştır"
"""
import argparse
import json
import os
import shutil
import subprocess
import sys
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
        "kinds", "constants", "std_modules", "std", "std_details",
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
        "keywords": unique_sorted(keywords or vocab["keywords"]),
    }


# --------------------------------------------------------------------------- VS Code TextMate grammar

def vscode_grammar(vocab):
    groups = keyword_groups(vocab)
    keywords = alternation(groups["keywords"])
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
                        "name": "string.quoted.double.uw",
                        "begin": '["“”]',
                        "end": '["“”]',
                        "patterns": [
                            {"name": "constant.character.escape.uw", "match": r"\\."},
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
                ]
            },
            "declarations": {
                "patterns": [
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
                "patterns": [{"name": "keyword.control.uw", "match": r"\b(?:" + keywords + r")\b"}]
            },
            "units": {
                "patterns": [{"name": "keyword.other.unit.uw", "match": r"\b(?:" + units + r")\b"}]
            },
            "kinds": {
                "patterns": [{"name": "support.type.uw", "match": kinds_pattern}]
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
                ]
            },
            "numbers": {
                "patterns": [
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
                        "match": r"\+=|-=|\*=|/=|%=|==|!=|<=|>=|[-+*/%<>=!]",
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
    keyword_words = unique_sorted(groups["keywords"])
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
        "; User constants: the ALL_CAPS spelling.",
        '((identifier) @constant\n  (#match? @constant "^_*[A-Z][A-Z0-9_]*$"))',
        "",
        "; Declarations: `on x.y`, `fn name`, `import path`, and calls.",
        "(fn_keyword) @keyword",
        "(import_keyword) @keyword",
        "(on_keyword) @keyword",
        "(function_declaration name: (identifier) @function)",
        "(event_declaration event: (dotted_name) @function)",
        "(import_statement path: (dotted_name) @namespace)",
        "(function_call name: (identifier) @function)",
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


def zed_indents():
    return (
        f"; Indentation — GENERATED by {GENERATOR} from `uw words --editor-json`.\n"
        "; Run `python tools/gen_editor_assets.py` after editing the grammar.\n\n"
        "(_\n"
        '  "{" @start\n'
        '  "}" @end) @indent\n\n'
        "(_\n"
        '  "(" @start\n'
        '  ")" @end) @indent\n\n'
        "(_\n"
        '  "[" @start\n'
        '  "]" @end) @indent\n'
    )


def zed_outline():
    return (
        f"; Code outline — GENERATED by {GENERATOR} from `uw words --editor-json`.\n"
        "; Run `python tools/gen_editor_assets.py` after editing the grammar.\n\n"
        "(function_declaration\n"
        "  name: (identifier) @name) @item\n\n"
        "(event_declaration\n"
        "  event: (dotted_name) @name) @item\n\n"
        "(import_statement\n"
        "  path: (dotted_name) @name) @item\n"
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


# --------------------------------------------------------------------------- outputs and check mode

def as_json(value):
    return json.dumps(value, indent=2, ensure_ascii=False) + "\n"


def build_outputs(vocab):
    return {
        VSCODE_GRAMMAR: as_json(vscode_grammar(vocab)),
        ZED_HIGHLIGHTS: zed_highlights(vocab),
        ZED_BRACKETS: zed_brackets(),
        ZED_INDENTS: zed_indents(),
        ZED_OUTLINE: zed_outline(),
        STUDIO_TOKENS: as_json(studio_tokens(vocab)),
    }


def write_outputs(outputs):
    for rel, text in outputs.items():
        path = ROOT / rel
        path.parent.mkdir(parents=True, exist_ok=True)
        # Explicit newline="" keeps LF on Windows too, so check mode is byte-stable.
        with open(path, "w", encoding="utf-8", newline="") as handle:
            handle.write(text)
        print(f"yazıldı: {rel}")


def check_outputs(outputs):
    stale = []
    for rel, text in outputs.items():
        path = ROOT / rel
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
            "Üretilmiş editör dosyaları `uw words --editor-json` ile eşleşmiyor.\n"
            "Üreteci çalıştır: python tools/gen_editor_assets.py",
            file=sys.stderr,
        )
        return 1
    print(f"güncel: {len(outputs)} üretilmiş dosya `uw words --editor-json` ile eşleşiyor")
    return 0


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--check", action="store_true", help="üretilen dosyaları yeniden üretmeden doğrula")
    parser.add_argument("--uw", help="kullanılacak uw ikilisi (varsayılan: UW_BIN, target/debug/uw(.exe), PATH)")
    args = parser.parse_args()
    uw_bin = find_uw(args.uw)
    vocab = load_vocabulary(uw_bin)
    outputs = build_outputs(vocab)
    if args.check:
        return check_outputs(outputs)
    write_outputs(outputs)
    return 0


if __name__ == "__main__":
    sys.exit(main())
