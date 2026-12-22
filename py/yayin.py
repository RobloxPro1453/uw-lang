"""Builds the published tree (GitHub's filtered `main`) as git objects only: no working file is touched.

    python py/yayin.py <scratch folder> [<folder with changed files> <path in it> ...]

Prints the tree. `studio/` is GitHub's own copy; a path given after the folder is taken from that folder instead.
Then: git commit-tree <tree> -p origin/main -F message, look at the diff, git push origin <commit>:main."""
import subprocess,os,sys
S=sys.argv[1]
def git(*a,inp=None,env=None): return subprocess.run(["git",*a],input=inp,capture_output=True,check=True,env=env).stdout
def ls(ref): 
    out={}
    for e in git("ls-tree","-r","-z",ref).split(b"\0"):
        if e: meta,p=e.split(b"\t",1); out[p.decode()]=meta.split()
    return out
head=ls("HEAD"); pub=ls("origin/main")
private=(".evrim/",".claude/",".codex/",".agent/",".agents/",".opencode/",".gemini/",".cursor/","py/arsiv/","py/yayin.py","studio/","docs/","AGENTS.md","CLAUDE.md","GEMINI.md")
tree={p:m for p,m in head.items() if not p.startswith(private)}
tree.update({p:m for p,m in pub.items() if p.startswith("studio/")})
tree.update({p:head.get(p,m) for p,m in pub.items() if p.startswith("docs/")})
extra=("docs/std/","docs/kilavuz/REHBER.md","docs/guide-classic.md","docs/bilgi/SIM_EKSIK.md","docs/bilgi/REUSE.md")
tree.update({p:m for p,m in head.items() if p.startswith(extra)})
env=dict(os.environ,GIT_INDEX_FILE=os.path.join(S,"yayin_%d.index"%os.getpid()))
git("update-index","--index-info",inp=b"".join(m[0]+b" "+m[2]+b"\t"+p.encode()+b"\n" for p,m in tree.items()),env=env)
for p in sys.argv[3:]:
    blob=git("hash-object","-w","--stdin","--path",p,inp=open(os.path.join(sys.argv[2],p),"rb").read()).strip()
    git("update-index","--add","--cacheinfo","100644",blob.decode(),p,env=env)
print(git("write-tree",env=env).decode().strip())
print("gone:",sorted(set(pub)-set(tree))[:60],file=sys.stderr)
