# System Architecture: `pagekey`

`pagekey` is a pure Rust CLI tool that manipulates PDF page structure and metadata directly via the `lopdf` library, with no external process dependencies (`pdftk`, `qpdf`, Java, or C++).

## Source Structure

```text
pagekey/
├── Cargo.toml           # Minimal dependencies: anyhow, clap, lopdf
├── src/
│   ├── main.rs          # CLI definition (clap derive) and dispatch for 6 subcommands
│   └── ops.rs           # Pure Rust PDF processing core (lopdf)
├── scripts/
│   └── arch-install.sh  # Quick install script for Arch Linux
└── .github/workflows/
    └── release.yml      # CI/CD build for macOS Universal DMG & Linux x86_64
```

## Core Processing Flow (`src/ops.rs`)

1. **Page Range Parsing (`parse_page_spec`, `parse_input_arg`):**
   - Supports 1-indexed page numbers, ascending ranges (`1-5`), reversed ranges (`5-1`), the `end` keyword (`2-end`), and comma-separated groups (`1-3,5,8-end`).
   - Parses `<file.pdf>:<range>` syntax when passing multiple input files to `merge`.

2. **Merging & Object Renumbering (`merge_pdfs`):**
   - Loads each PDF file and calls `doc.renumber_objects_with(max_id)` to avoid `ObjectId` collisions.
   - Collects the root `Catalog` and `Pages` node, updates the `Parent` reference of each selected page, and updates `Count` and `Kids` in the exact order specified by the user.
   - Removes old `Outlines` to keep the `Catalog` structure clean, then calls `renumber_objects()` and `adjust_zero_pages()`.

3. **Safe File Writing (`save_document_safely`):**
   - Always writes output to a temporary file in the same directory (`.<filename>.<pid>.tmp`) before calling `fs::rename` to the destination path.
   - Ensures the source file is never corrupted if writing fails during an in-place overwrite (e.g., `pagekey meta` without `-o`).
