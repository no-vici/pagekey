<p align="center">
  <img src="assets/pagekey.svg" width="96" alt="pagekey logo">
</p>

# pagekey

Minimalist, Zero-Bloat Pure Rust PDF Page & Metadata CLI Tool.

## Installation & Quick Start

```bash
cargo build --release
```

### CLI Usage

```bash
# 1. Merge PDFs (supports page range selection directly after each filename)
pagekey merge front.pdf book.pdf:2-end back.pdf -o final.pdf

# 2. Split pages (extract a page range or burst into individual pages)
pagekey split book.pdf --pages 1-5,10 -o extract.pdf
pagekey burst book.pdf --out-dir ./pages/

# 3. Delete pages
pagekey delete book.pdf --pages 1,4 -o cleaned.pdf

# 4. Rotate pages (90, 180, or 270 degrees for all or specified pages)
pagekey rotate book.pdf --deg 90 --pages 3,5 -o rotated.pdf

# 5. View & edit Metadata (Title, Author, Subject, Creator, Producer)
pagekey meta book.pdf --show
pagekey meta book.pdf --producer "OpenOffice 2002" --title "Book Title" -o out.pdf
```

See the full user guide at [docs/pagekey-manual/MANUAL.md](docs/pagekey-manual/MANUAL.md) and the system architecture at [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md).
