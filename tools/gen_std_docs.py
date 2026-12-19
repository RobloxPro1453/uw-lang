#!/usr/bin/env python3
"""Generate the std.* reference pages from the doc comments in crates/uw_core/std/*.uw.

A doc comment is a block of contiguous `//` lines directly above a declaration (a top-level
`fn`/`class`/`var`/`const`, a class field or a class method), with no blank line between the
block and the declaration.  The first comment block of a file is the module header; any other
comment block that is not attached to a declaration is kept verbatim as a free note on the
module page.  A declaration without a doc comment is never dropped: its entry carries an
explicit "Doc yorumu eksik" marker and the generator prints a warning naming it.

The doc text itself is copied verbatim from the source comments (kept in the source language);
the page chrome (titles, table labels, generated notice) is Turkish.

Outputs (all deterministic: no timestamps or randomness, UTF-8, LF newlines, stable sort):
  docs/std/README.md        index of the standard library modules
  docs/std/<module>.md      one page per crates/uw_core/std/<module>.uw

Run:
  python tools/gen_std_docs.py            # write docs/std/*
  python tools/gen_std_docs.py --check    # verify committed pages; stale/missing/extra -> exit 1
"""
import argparse
import os
import sys
import tempfile
from dataclasses import dataclass, field
from pathlib import Path
from typing import List, Optional, Tuple

# Keep Turkish messages valid UTF-8 even when Windows redirects stdout/stderr to a pipe.
for _stream in (sys.stdout, sys.stderr):
    if hasattr(_stream, "reconfigure"):
        _stream.reconfigure(encoding="utf-8")

ROOT = Path(__file__).resolve().parent.parent
STD_DIR = "crates/uw_core/std"
DOCS_DIR = "docs/std"
INDEX_NAME = "README.md"
GENERATOR = "tools/gen_std_docs.py"
MISSING_DOC = "Doc yorumu yok"


@dataclass
class Param:
    name: str
    type: Optional[str]
    default: Optional[str]
    raw: str


@dataclass
class Function:
    name: str
    signature: str
    params: List[Param]
    returns: Optional[str]
    doc: Optional[List[str]]
    line: int


@dataclass
class Field:
    name: str
    declaration: str
    value: Optional[str]
    doc: Optional[List[str]]
    line: int


@dataclass
class Class:
    name: str
    signature: str
    doc: Optional[List[str]]
    fields: List[Field]
    methods: List[Function]
    line: int


@dataclass
class GlobalVar:
    name: str
    keyword: str
    declaration: str
    doc: Optional[List[str]]
    line: int


@dataclass
class Note:
    line: int
    lines: List[str]


@dataclass
class Module:
    name: str
    source: str
    header: Optional[List[str]]
    notes: List[Note] = field(default_factory=list)
    functions: List[Function] = field(default_factory=list)
    classes: List[Class] = field(default_factory=list)
    variables: List[GlobalVar] = field(default_factory=list)


# --------------------------------------------------------------------------- source scanning

def sanitize_code(line: str) -> str:
    """Blank out string literals and comments, keeping character positions (for braces)."""
    out = []
    i = 0
    n = len(line)
    in_string = False
    escape = False
    while i < n:
        ch = line[i]
        if in_string:
            if escape:
                escape = False
            elif ch == "\\":
                escape = True
            elif ch == '"':
                in_string = False
            out.append(" ")
            i += 1
            continue
        if ch == '"':
            in_string = True
            out.append(" ")
            i += 1
            continue
        if ch == "/" and i + 1 < n and line[i + 1] in "/*":
            out.extend(" " * (n - i))
            break
        if ch == "#":
            color = line[i + 1:i + 7]
            if not (len(color) == 6 and all(c in "0123456789abcdefABCDEF" for c in color)):
                out.extend(" " * (n - i))
                break
        out.append(ch)
        i += 1
    if len(out) < n:
        out.extend(" " * (n - len(out)))
    return "".join(out)


def comment_text(raw: str) -> str:
    """The text after `//` on a comment line, with at most one leading space removed."""
    s = raw.lstrip()
    if not s.startswith("//"):
        return s.rstrip()
    s = s[2:]
    if s.startswith(" "):
        s = s[1:]
    return s.rstrip()


def split_top_level(text: str, sep: str) -> List[str]:
    parts: List[str] = []
    current: List[str] = []
    depth = 0
    in_string = False
    escape = False
    for ch in text:
        if in_string:
            current.append(ch)
            if escape:
                escape = False
            elif ch == "\\":
                escape = True
            elif ch == '"':
                in_string = False
            continue
        if ch == '"':
            in_string = True
            current.append(ch)
            continue
        if ch in "([{":
            depth += 1
        elif ch in ")]}":
            depth = max(0, depth - 1)
        if ch == sep and depth == 0:
            parts.append("".join(current))
            current = []
        else:
            current.append(ch)
    parts.append("".join(current))
    return parts


def split_top_level_once(text: str, sep: str) -> Optional[Tuple[str, str]]:
    parts = split_top_level(text, sep)
    if len(parts) < 2:
        return None
    return parts[0], sep.join(parts[1:])


def find_matching(text: str, open_index: int, opener: str, closer: str) -> int:
    depth = 0
    in_string = False
    escape = False
    for index in range(open_index, len(text)):
        ch = text[index]
        if in_string:
            if escape:
                escape = False
            elif ch == "\\":
                escape = True
            elif ch == '"':
                in_string = False
            continue
        if ch == '"':
            in_string = True
            continue
        if ch == opener:
            depth += 1
        elif ch == closer:
            depth -= 1
            if depth == 0:
                return index
    raise ValueError(f"unclosed `{opener}` in signature: {text}")


def find_open_brace(lines: List[str], index: int) -> Tuple[str, int, int]:
    """Collect a declaration signature up to its opening `{`; may span lines."""
    first = sanitize_code(lines[index])
    column = first.find("{")
    if column != -1:
        return " ".join(lines[index][:column].split()), index, column
    parts = [lines[index]]
    at = index + 1
    while at < len(lines):
        sanitized = sanitize_code(lines[at])
        column = sanitized.find("{")
        if column != -1:
            parts.append(lines[at][:column])
            return " ".join(" ".join(parts).split()), at, column
        parts.append(lines[at])
        at += 1
    raise ValueError(f"line {index + 1}: declaration has no opening brace")


def match_block(lines: List[str], open_line: int, open_column: int) -> Tuple[int, int]:
    """Return (line index, column) of the `}` matching the `{` at (open_line, open_column)."""
    depth = 0
    for at in range(open_line, len(lines)):
        sanitized = sanitize_code(lines[at])
        start = open_column if at == open_line else 0
        for column in range(start, len(sanitized)):
            ch = sanitized[column]
            if ch == "{":
                depth += 1
            elif ch == "}":
                depth -= 1
                if depth == 0:
                    return at, column
    raise ValueError(f"unclosed `{{` starting at line {open_line + 1}")


def parse_params(text: str) -> List[Param]:
    text = text.strip()
    if not text:
        return []
    params: List[Param] = []
    for raw in split_top_level(text, ","):
        raw = raw.strip()
        if not raw:
            continue
        left = raw
        default: Optional[str] = None
        split_default = split_top_level_once(raw, "=")
        if split_default is not None:
            left, default = split_default[0].strip(), split_default[1].strip()
        split_type = split_top_level_once(left, ":")
        if split_type is not None:
            name, type_name = split_type[0].strip(), split_type[1].strip()
        else:
            name, type_name = left.strip(), None
        params.append(Param(name=name, type=type_name, default=default, raw=raw))
    return params


def parse_function(signature: str, line: int) -> Function:
    signature = " ".join(signature.split())
    if not signature.startswith("fn "):
        raise ValueError(f"line {line}: not a function signature: {signature}")
    rest = signature[3:].strip()
    open_index = rest.find("(")
    if open_index == -1:
        raise ValueError(f"line {line}: function signature has no parameter list: {signature}")
    name = rest[:open_index].strip()
    close_index = find_matching(rest, open_index, "(", ")")
    params = parse_params(rest[open_index + 1:close_index])
    tail = rest[close_index + 1:].strip()
    returns: Optional[str] = None
    if tail.startswith("->"):
        returns = tail[2:].strip()
    elif tail.startswith(":"):
        # The UI kind spelling (`fn panel(...): ui {`) names its return type after `:`.
        returns = tail[1:].strip()
    elif tail:
        raise ValueError(f"line {line}: unexpected text after parameters in: {signature}")
    if not name:
        raise ValueError(f"line {line}: function signature has no name: {signature}")
    return Function(name=name, signature=signature, params=params, returns=returns, doc=None, line=line)


def parse_field(declaration: str, line: int) -> Field:
    declaration = " ".join(declaration.split())
    cut = len(declaration)
    for marker in ("=", ":", " "):
        position = declaration.find(marker)
        if position != -1:
            cut = min(cut, position)
    name = declaration[:cut].strip()
    if not name:
        raise ValueError(f"line {line}: field has no name: {declaration}")
    value: Optional[str] = None
    split = split_top_level_once(declaration, "=")
    if split is not None:
        value = split[1].strip()
    return Field(name=name, declaration=declaration, value=value, doc=None, line=line)


def parse_class_body(lines: List[str], numbers: List[int]) -> Tuple[List[Field], List[Function], List[Note]]:
    fields: List[Field] = []
    methods: List[Function] = []
    notes: List[Note] = []
    pending: Optional[Note] = None
    at = 0
    while at < len(lines):
        raw = lines[at]
        number = numbers[at]
        stripped = raw.strip()
        if stripped == "":
            if pending is not None:
                notes.append(pending)
                pending = None
            at += 1
            continue
        if raw.lstrip().startswith("//"):
            text = comment_text(raw)
            if pending is None:
                pending = Note(line=number, lines=[text])
            else:
                pending.lines.append(text)
            at += 1
            continue
        if raw.lstrip().startswith("fn "):
            signature, open_line, open_column = find_open_brace(lines, at)
            function = parse_function(signature, number)
            if pending is not None:
                function.doc = pending.lines
                pending = None
            close_line, _ = match_block(lines, open_line, open_column)
            methods.append(function)
            at = close_line + 1
            continue
        item = parse_field(stripped, number)
        if pending is not None:
            item.doc = pending.lines
            pending = None
        fields.append(item)
        at += 1
    if pending is not None:
        notes.append(pending)
    return fields, methods, notes


def parse_module(name: str, source: str, text: str) -> Module:
    lines = text.splitlines()
    numbers = list(range(1, len(lines) + 1))
    start = 0
    header_lines: List[str] = []
    if lines and lines[0].lstrip().startswith("//"):
        while start < len(lines) and lines[start].lstrip().startswith("//"):
            header_lines.append(comment_text(lines[start]))
            start += 1
    module = Module(
        name=name,
        source=source,
        header=header_lines if header_lines else None,
    )
    pending: Optional[Note] = None
    at = start
    while at < len(lines):
        raw = lines[at]
        number = numbers[at]
        stripped = raw.strip()
        if stripped == "":
            if pending is not None:
                module.notes.append(pending)
                pending = None
            at += 1
            continue
        if raw.lstrip().startswith("//"):
            content = comment_text(raw)
            if pending is None:
                pending = Note(line=number, lines=[content])
            else:
                pending.lines.append(content)
            at += 1
            continue
        indent = raw.lstrip()
        if indent.startswith("fn "):
            signature, open_line, open_column = find_open_brace(lines, at)
            function = parse_function(signature, number)
            if pending is not None:
                function.doc = pending.lines
                pending = None
            close_line, _ = match_block(lines, open_line, open_column)
            module.functions.append(function)
            at = close_line + 1
            continue
        if indent.startswith("class "):
            signature, open_line, open_column = find_open_brace(lines, at)
            normalized = " ".join(signature.split())
            rest = normalized[len("class "):].strip()
            parts = rest.split(None, 1)
            if not parts:
                raise ValueError(f"line {number}: class has no name: {normalized}")
            klass = Class(name=parts[0], signature=normalized, doc=None, fields=[], methods=[], line=number)
            if pending is not None:
                klass.doc = pending.lines
                pending = None
            close_line, close_column = match_block(lines, open_line, open_column)
            body: List[str] = []
            body_numbers: List[int] = []
            if open_line == close_line:
                body.append(lines[open_line][open_column + 1:close_column])
                body_numbers.append(numbers[open_line])
            else:
                body.append(lines[open_line][open_column + 1:])
                body_numbers.append(numbers[open_line])
                for offset in range(open_line + 1, close_line):
                    body.append(lines[offset])
                    body_numbers.append(numbers[offset])
                body.append(lines[close_line][:close_column])
                body_numbers.append(numbers[close_line])
            klass.fields, klass.methods, body_notes = parse_class_body(body, body_numbers)
            module.notes.extend(body_notes)
            module.classes.append(klass)
            at = close_line + 1
            continue
        if indent.startswith("var ") or indent.startswith("const "):
            keyword = "var" if indent.startswith("var ") else "const"
            declaration = " ".join(indent.split())
            rest = declaration[len(keyword):].strip()
            cut = len(rest)
            for marker in ("=", ":", " "):
                position = rest.find(marker)
                if position != -1:
                    cut = min(cut, position)
            var_name = rest[:cut].strip()
            if not var_name:
                raise ValueError(f"line {number}: variable has no name: {declaration}")
            item = GlobalVar(name=var_name, keyword=keyword, declaration=declaration, doc=None, line=number)
            if pending is not None:
                item.doc = pending.lines
                pending = None
            module.variables.append(item)
            at += 1
            continue
        if pending is not None:
            module.notes.append(pending)
            pending = None
        at += 1
    if pending is not None:
        module.notes.append(pending)
    return module


def load_modules(root: Path) -> List[Module]:
    std_dir = root / STD_DIR
    if not std_dir.is_dir():
        raise SystemExit(f"std kaynak klasörü yok: {std_dir}")
    modules: List[Module] = []
    for path in sorted(std_dir.glob("*.uw"), key=lambda item: item.name):
        relative = f"{STD_DIR}/{path.name}"
        try:
            text = path.read_bytes().decode("utf-8")
        except UnicodeDecodeError as error:
            raise SystemExit(f"{relative}: UTF-8 değil: {error}")
        modules.append(parse_module(path.stem, relative, text))
    if not modules:
        raise SystemExit(f"std kaynak dosyası bulunamadı: {std_dir}/*.uw")
    return modules


# --------------------------------------------------------------------------- markdown rendering

def fence_for(content: str, language: str = "") -> str:
    """A backtick fence longer than any backtick run inside the content."""
    longest = 0
    run = 0
    for ch in content:
        if ch == "`":
            run += 1
            longest = max(longest, run)
        else:
            run = 0
    fence = "`" * max(3, longest + 1)
    return f"{fence}{language}\n{content}\n{fence}"


def render_paragraphs(lines: List[str]) -> List[str]:
    """Doc comment lines to markdown blocks: soft-wrapped lines join, blank lines split."""
    blocks: List[str] = []
    paragraph: List[str] = []
    fence: Optional[str] = None
    fence_lines: List[str] = []

    def flush_paragraph() -> None:
        if paragraph:
            blocks.append(" ".join(paragraph))
            paragraph.clear()

    for raw in lines:
        stripped = raw.strip()
        if fence is not None:
            if stripped == fence:
                blocks.append(fence_for("\n".join(fence_lines), ""))
                fence = None
                fence_lines = []
            else:
                fence_lines.append(raw)
            continue
        if stripped.startswith("```"):
            flush_paragraph()
            fence = stripped
            fence_lines = []
            continue
        if stripped == "":
            flush_paragraph()
            continue
        paragraph.append(stripped)
    if fence is not None:
        blocks.append(fence_for("\n".join(fence_lines), ""))
    flush_paragraph()
    return blocks


def code_cell(value: Optional[str]) -> str:
    if value is None or value == "":
        return "—"
    return "`" + value.replace("|", "\\|").replace("`", "\\`") + "`"


def table_cell(text: str) -> str:
    return " ".join(text.split()).replace("|", "\\|")


def inline_doc(lines: Optional[List[str]]) -> str:
    """A doc block flattened for a table cell."""
    if not lines:
        return MISSING_DOC
    text = table_cell(" ".join(part.strip() for part in lines if part.strip()))
    return text if text else MISSING_DOC


def render_doc_block(doc: Optional[List[str]]) -> List[str]:
    if not doc:
        return [f"_{MISSING_DOC}: kaynak dosyada bu öğe için açıklama yorumu yok._"]
    blocks = render_paragraphs(doc)
    if not blocks:
        return [f"_{MISSING_DOC}: kaynak dosyada bu öğe için açıklama yorumu yok._"]
    out: List[str] = []
    for index, block in enumerate(blocks):
        if index:
            out.append("")
        out.append(block)
    return out


def render_function(function: Function, level: int) -> List[str]:
    hashes = "#" * level
    out = [f"{hashes} `{function.name}`", "", fence_for(function.signature, "uw"), ""]
    out.extend(render_doc_block(function.doc))
    if function.params:
        out += ["", "**Parametreler**", "", "| Parametre | Tür | Varsayılan |", "|---|---|---|"]
        for param in function.params:
            type_cell = code_cell(param.type) if param.type is not None else "—"
            out.append(f"| `{table_cell(param.name)}` | {type_cell} | {code_cell(param.default)} |")
    out.append("")
    if function.returns is not None:
        out.append(f"**Dönüş:** `{function.returns}`")
    else:
        out.append("**Dönüş:** yok (imzada `->` belirtilmemiş)")
    return out


def render_class(klass: Class) -> List[str]:
    out = [f"### `{klass.name}`", "", fence_for(klass.signature, "uw"), ""]
    out.extend(render_doc_block(klass.doc))
    if klass.fields:
        out += ["", "**Alanlar**", "", "| Alan | Değer | Açıklama |", "|---|---|---|"]
        for item in klass.fields:
            out.append(f"| `{table_cell(item.name)}` | {code_cell(item.value)} | {inline_doc(item.doc)} |")
    if klass.methods:
        out += ["", "**Yöntemler**", ""]
        for index, method in enumerate(klass.methods):
            if index:
                out.append("")
            out.extend(render_function(method, 4))
    return out


def module_counts(module: Module) -> Tuple[int, int, int, int]:
    """(top-level functions, classes, variables, entries without a doc comment)."""
    missing = 0
    for function in module.functions:
        missing += 0 if function.doc else 1
    for klass in module.classes:
        missing += 0 if klass.doc else 1
        for item in klass.fields:
            missing += 0 if item.doc else 1
        for method in klass.methods:
            missing += 0 if method.doc else 1
    for variable in module.variables:
        missing += 0 if variable.doc else 1
    if not module.header:
        missing += 1
    return len(module.functions), len(module.classes), len(module.variables), missing


def module_summary(module: Module) -> str:
    """First sentence of the module header, after the `std/<file>.uw — ` title."""
    if not module.header:
        return MISSING_DOC
    text = " ".join(part.strip() for part in module.header if part.strip())
    marker = "—"
    if marker in text:
        text = text.split(marker, 1)[1].strip()
    position = text.find(". ")
    if position != -1:
        text = text[:position + 1]
    return table_cell(text) if text else MISSING_DOC


def generated_notice(source: Optional[str], index_link: bool) -> List[str]:
    lines = ["> Üretilmiştir: elle düzenlemeyin."]
    if source is not None:
        lines[0] += f" Kaynak: `{source}` doc yorumları."
    else:
        lines[0] += f" Kaynak: `{STD_DIR}/*.uw` doc yorumları."
    regenerate = f"> Yeniden üret: `python {GENERATOR}`; güncellik denetimi: `python {GENERATOR} --check`."
    if index_link:
        regenerate += " İndeks: [std.* başvurusu](README.md)."
    lines.append(regenerate)
    return lines


def render_module(module: Module) -> str:
    lines: List[str] = [f"# `std.{module.name}`", ""]
    lines.extend(generated_notice(module.source, index_link=True))
    lines.append("")
    if module.header:
        lines.extend(render_paragraphs(module.header))
    else:
        lines.append(f"_{MISSING_DOC}: kaynak dosyada modül başlığı yok._")
    lines.append("")
    lines.append(f"Kaynak dosya: `{module.source}` · Fonksiyon: {len(module.functions)} · "
                 f"Sınıf: {len(module.classes)} · Değişken: {len(module.variables)}")
    if module.functions:
        lines += ["", "## Fonksiyonlar", ""]
        for index, function in enumerate(module.functions):
            if index:
                lines.append("")
            lines.extend(render_function(function, 3))
    if module.classes:
        lines += ["", "## Sınıflar", ""]
        for index, klass in enumerate(module.classes):
            if index:
                lines.append("")
            lines.extend(render_class(klass))
    if module.variables:
        lines += ["", "## Değişkenler", "", "| Değişken | Kaynak | Açıklama |", "|---|---|---|"]
        for variable in module.variables:
            lines.append(f"| `{table_cell(variable.name)}` | `{table_cell(variable.declaration)}` | {inline_doc(variable.doc)} |")
    if module.notes:
        lines += ["", "## Ek notlar", "",
                  "_Bir bildirimin hemen üstünde yer almayan serbest yorumlar; kaynak sırasıyla ve kaynaktaki satır düzeniyle._"]
        for note in module.notes:
            lines += ["", f"### Satır {note.line}", ""]
            content = "\n".join(note.lines)
            lines.append(fence_for(content, "text"))
    return "\n".join(lines).rstrip() + "\n"


def render_index(modules: List[Module]) -> str:
    lines: List[str] = ["# UW standart kütüphanesi (`std.*`) başvurusu", ""]
    lines.extend(generated_notice(None, index_link=False))
    lines += [
        "",
        "Bu sayfalar `crates/uw_core/std/*.uw` dosyalarındaki doc yorumlarından üretilir. "
        "Açıklama metinleri kaynaktaki doc yorumlarından birebir alınır (kaynak diliyle); "
        "başlıklar, tablo etiketleri ve üretim notları Türkçedir. Bir öğenin kaynakta doc yorumu "
        f"yoksa sayfada **{MISSING_DOC}** diye açıkça işaretlenir, üreteç de uyarı basar.",
        "",
        "| Modül | Kaynak | Fonksiyon | Sınıf | Değişken | Doc yorumu eksik | Özet |",
        "|---|---|---|---|---|---|---|",
    ]
    for module in modules:
        functions, classes, variables, missing = module_counts(module)
        lines.append(
            f"| [`std.{module.name}`]({module.name}.md) | `{module.source}` | {functions} | {classes} | "
            f"{variables} | {missing} | {module_summary(module)} |"
        )
    return "\n".join(lines).rstrip() + "\n"


def collect_warnings(modules: List[Module]) -> List[str]:
    warnings: List[str] = []

    def warn(qualified: str, source: str, line: int) -> None:
        warnings.append(f"doc yorumu yok: {qualified} ({source}:{line})")

    for module in modules:
        if not module.header:
            warnings.append(f"modül başlığı yok: std.{module.name} ({module.source}:1)")
        for function in module.functions:
            if not function.doc:
                warn(f"std.{module.name}.{function.name}", module.source, function.line)
        for klass in module.classes:
            if not klass.doc:
                warn(f"std.{module.name}.{klass.name}", module.source, klass.line)
            for item in klass.fields:
                if not item.doc:
                    warn(f"std.{module.name}.{klass.name}.{item.name}", module.source, item.line)
            for method in klass.methods:
                if not method.doc:
                    warn(f"std.{module.name}.{klass.name}.{method.name}", module.source, method.line)
        for variable in module.variables:
            if not variable.doc:
                warn(f"std.{module.name}.{variable.name}", module.source, variable.line)
    return warnings


def build_outputs(root: Path) -> Tuple[dict, List[str]]:
    modules = load_modules(root)
    outputs = {}
    for module in modules:
        outputs[f"{DOCS_DIR}/{module.name}.md"] = render_module(module)
    outputs[f"{DOCS_DIR}/{INDEX_NAME}"] = render_index(modules)
    warnings = collect_warnings(modules)
    return outputs, warnings


# --------------------------------------------------------------------------- output and check mode

def unexpected_files(root: Path, outputs: dict) -> List[str]:
    docs_dir = root / DOCS_DIR
    if not docs_dir.is_dir():
        return []
    expected = set(outputs)
    extra = []
    for path in sorted(docs_dir.rglob("*"), key=lambda item: item.as_posix()):
        if not path.is_file():
            continue
        relative = path.relative_to(root).as_posix()
        if relative not in expected:
            extra.append(relative)
    return extra


def write_atomic(path: Path, text: str) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    handle = None
    temp_path = None
    try:
        fd, temp_name = tempfile.mkstemp(prefix="." + path.name + ".", suffix=".tmp", dir=str(path.parent))
        temp_path = Path(temp_name)
        handle = os.fdopen(fd, "w", encoding="utf-8", newline="")
        handle.write(text)
        handle.flush()
        os.fsync(handle.fileno())
        handle.close()
        handle = None
        os.replace(str(temp_path), str(path))
        temp_path = None
    finally:
        if handle is not None:
            handle.close()
        if temp_path is not None and temp_path.exists():
            try:
                temp_path.unlink()
            except OSError:
                pass


def write_outputs(root: Path, outputs: dict) -> None:
    for relative in sorted(outputs):
        text = outputs[relative]
        path = root / relative
        write_atomic(path, text)
        print(f"yazıldı: {relative}")


def check_outputs(root: Path, outputs: dict) -> int:
    stale = []
    for relative in sorted(outputs):
        text = outputs[relative]
        path = root / relative
        if not path.is_file():
            stale.append((relative, "eksik"))
            continue
        if path.read_bytes() != text.encode("utf-8"):
            stale.append((relative, "bayat"))
    for relative in unexpected_files(root, outputs):
        stale.append((relative, "fazla"))
    if stale:
        for relative, reason in stale:
            print(f"{reason}: {relative}", file=sys.stderr)
        print(
            "Üretilmiş std belgeleri `crates/uw_core/std/*.uw` doc yorumlarıyla eşleşmiyor.\n"
            f"Üreteci çalıştır: python {GENERATOR}",
            file=sys.stderr,
        )
        return 1
    print(f"güncel: {len(outputs)} üretilmiş dosya `{STD_DIR}/*.uw` doc yorumlarıyla eşleşiyor")
    return 0


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--check", action="store_true", help="üretilen belgeleri yazmadan güncelliklerini doğrula")
    args = parser.parse_args()
    outputs, warnings = build_outputs(ROOT)
    for warning in warnings:
        print(f"uyarı: {warning}", file=sys.stderr)
    if warnings:
        print(
            f"uyarı: {len(warnings)} öğede doc yorumu yok; belgelerde `{MISSING_DOC}` diye işaretlendi",
            file=sys.stderr,
        )
    if args.check:
        return check_outputs(ROOT, outputs)
    write_outputs(ROOT, outputs)
    for relative in unexpected_files(ROOT, outputs):
        print(
            f"uyarı: beklenmeyen dosya {relative} (kaynakta karşılığı yok; elle silinmedi)",
            file=sys.stderr,
        )
    return 0


if __name__ == "__main__":
    sys.exit(main())
