"""docs/kilavuz/REHBER.md: the Turkish guide. Its words are here in `docs/kilavuz/rehber.metin.md`, its code is guide.md's own.

`{{n}}` in the words stands for the n-th code block of docs/guide.md, so an example is written and tested once.
"""
import re, pathlib
root = pathlib.Path(__file__).resolve().parent.parent
blocks = re.findall(r"```(?:uw|text)\n.*?```", (root / "docs/guide.md").read_text(encoding="utf8"), re.S)
words = (root / "docs/kilavuz/rehber.metin.md").read_text(encoding="utf8")
said = [int(n) for n in re.findall(r"\{\{(\d+)\}\}", words)]
left = sorted(set(range(1, len(blocks) + 1)) - set(said))
if left:
    print("not in the Turkish guide:", *[f"{n}: {blocks[n - 1].splitlines()[1]}" for n in left], sep="\n  ")
out = re.sub(r"\{\{(\d+)\}\}", lambda m: blocks[int(m[1]) - 1], words)
(root / "docs/kilavuz/REHBER.md").write_text(out, encoding="utf8", newline="\n")
print(len(blocks), "examples")
