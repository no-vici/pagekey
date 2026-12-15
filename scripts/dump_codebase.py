import os, pathlib

root = pathlib.Path(".")
out_file = root / "pagekey_codebase.txt"
skip_dirs = {".git", "target", "dist"}
skip_exts = {".pdf", ".png", ".jpg", ".jpeg", ".svg", ".log", ".tuc", ".pgf", ".epub"}
skip_files = {"Cargo.lock", "pagekey_codebase.txt"}

files = []
for dirpath, dirnames, filenames in os.walk(root):
    dirnames[:] = sorted(d for d in dirnames if d not in skip_dirs)
    for fn in sorted(filenames):
        p = pathlib.Path(dirpath) / fn
        if fn in skip_files or p.suffix.lower() in skip_exts:
            continue
        files.append(p)

with out_file.open("w", encoding="utf-8") as out:
    for p in files:
        out.write(f"=== {p.relative_to(root)} ===\n")
        try:
            out.write(p.read_text(encoding="utf-8"))
        except UnicodeDecodeError:
            out.write("[binary or non-UTF-8 file skipped]\n")
        out.write("\n\n")

print(f"Dumped codebase text to {out_file}")
