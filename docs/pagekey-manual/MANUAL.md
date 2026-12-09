# `pagekey` User Manual

## 1. Page Selection Expressions (`--pages` and `file.pdf:<range>`)

`pagekey` uses 1-based page indexing (`1`-indexed):

- **Single page:** `1`, `5`
- **Ascending range:** `1-5` (pages 1 through 5)
- **Reversed range:** `5-1` (pages 5 down to 1)
- **To end of document:** `2-end` or `2-`
- **From start of document:** `-5` (equivalent to `1-5`)
- **Multiple comma-separated groups:** `1-3,5,8-end`

## 2. Subcommands

### `merge` — Merge multiple PDF files
```bash
pagekey merge <INPUTS...> -o <OUTPUT>
```
Example:
```bash
pagekey merge front.pdf book.pdf:2-end back.pdf -o final.pdf
```

### `split` — Extract a page range into a new file
```bash
pagekey split <INPUT> --pages <RANGE> -o <OUTPUT>
```
Example:
```bash
pagekey split book.pdf --pages 1-5,10,12-end -o extract.pdf
```

### `burst` — Split each page into an individual file
```bash
pagekey burst <INPUT> [--out-dir <DIR>]
```
By default, saves to `./pages/` using the naming format `<original_name>_001.pdf`, `<original_name>_002.pdf`, ...

### `delete` — Remove pages from a PDF file
```bash
pagekey delete <INPUT> --pages <RANGE> -o <OUTPUT>
```
Example:
```bash
pagekey delete book.pdf --pages 1,4,10-12 -o cleaned.pdf
```

### `rotate` — Rotate pages clockwise
```bash
pagekey rotate <INPUT> --deg <90|180|270> [--pages <RANGE>] -o <OUTPUT>
```
If `--pages` is omitted, all pages in the document are rotated. The rotation angle is added to each page's existing `Rotate` attribute and normalized modulo `360`.

### `meta` — View and edit Metadata
```bash
# View current metadata
pagekey meta book.pdf --show

# Edit metadata (safely overwrites in place if -o is omitted)
pagekey meta book.pdf \
  --title "Book Title" \
  --author "Author Name" \
  --subject "Subject" \
  --creator "notekey" \
  --producer "pagekey" \
  -o out.pdf
```
