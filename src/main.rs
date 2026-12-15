mod ops;

use anyhow::{Context, Result};
use clap::{Parser, Subcommand};
use lopdf::Document;
use std::path::PathBuf;

#[derive(Parser)]
#[command(
    name = "pagekey",
    version,
    about = "Minimalist Rust PDF CLI (merge, split, burst, delete, rotate, meta)"
)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Merge multiple PDF files (supports page ranges: file.pdf:2-end)
    Merge {
        /// Input PDF files (e.g., front.pdf book.pdf:2-end back.pdf)
        #[arg(required = true)]
        inputs: Vec<String>,

        /// Output PDF path
        #[arg(short, long)]
        output: PathBuf,
    },

    /// Extract a page range into a new PDF file
    Split {
        /// Input PDF file
        input: PathBuf,

        /// Page range to extract (e.g., 1-5,8,10-end)
        #[arg(short, long)]
        pages: String,

        /// Output PDF path
        #[arg(short, long)]
        output: PathBuf,
    },

    /// Split each page into an individual PDF file
    Burst {
        /// Input PDF file
        input: PathBuf,

        /// Directory to save individual pages
        #[arg(short, long, default_value = "./pages")]
        out_dir: PathBuf,
    },

    /// Remove specified pages from a PDF file
    Delete {
        /// Input PDF file
        input: PathBuf,

        /// Page range to delete (e.g., 1,4,10-12)
        #[arg(short, long)]
        pages: String,

        /// Output PDF path
        #[arg(short, long)]
        output: PathBuf,
    },

    /// Rotate PDF pages clockwise (90, 180, or 270 degrees)
    Rotate {
        /// Input PDF file
        input: PathBuf,

        /// Clockwise rotation angle (90, 180, 270)
        #[arg(short, long)]
        deg: i64,

        /// Page range to rotate (rotates all pages if omitted)
        #[arg(short, long)]
        pages: Option<String>,

        /// Output PDF path
        #[arg(short, long)]
        output: PathBuf,
    },

    /// View or edit PDF Metadata
    Meta {
        /// Input PDF file
        input: PathBuf,

        /// Display metadata fields
        #[arg(long)]
        show: bool,

        #[arg(long)]
        title: Option<String>,

        #[arg(long)]
        author: Option<String>,

        #[arg(long)]
        subject: Option<String>,

        #[arg(long)]
        creator: Option<String>,

        #[arg(long)]
        producer: Option<String>,

        /// Output PDF path (overwrites input atomically if omitted)
        #[arg(short, long)]
        output: Option<PathBuf>,
    },
}

fn main() -> Result<()> {
    let cli = Cli::parse();

    match cli.command {
        Commands::Merge { inputs, output } => {
            let mut parsed_inputs = Vec::new();
            for item in inputs {
                let (path, spec_opt) = ops::parse_input_arg(&item);
                let pages = match spec_opt {
                    Some(spec) => {
                        let doc = Document::load(&path)
                            .with_context(|| format!("Failed to open PDF '{}'", path.display()))?;
                        let max = doc.get_pages().len() as u32;
                        Some(ops::parse_page_spec(&spec, max)?)
                    }
                    None => None,
                };
                parsed_inputs.push((path, pages));
            }
            ops::merge_pdfs(&parsed_inputs, &output)?;
            println!("Merged -> {}", output.display());
        }

        Commands::Split { input, pages, output } => {
            ops::split_pdf(&input, &pages, &output)?;
            println!("Split -> {}", output.display());
        }

        Commands::Burst { input, out_dir } => {
            let count = ops::burst_pdf(&input, &out_dir)?;
            println!("Burst {} pages into '{}'", count, out_dir.display());
        }

        Commands::Delete { input, pages, output } => {
            ops::delete_pages(&input, &pages, &output)?;
            println!("Deleted pages -> {}", output.display());
        }

        Commands::Rotate {
            input,
            deg,
            pages,
            output,
        } => {
            ops::rotate_pages(&input, deg, pages.as_deref(), &output)?;
            println!("Rotated pages -> {}", output.display());
        }

        Commands::Meta {
            input,
            show,
            title,
            author,
            subject,
            creator,
            producer,
            output,
        } => {
            let no_updates = title.is_none()
                && author.is_none()
                && subject.is_none()
                && creator.is_none()
                && producer.is_none();

            if no_updates {
                ops::show_metadata(&input)?;
            } else {
                let target = output.unwrap_or_else(|| input.clone());
                ops::update_metadata(
                    &input,
                    title.as_deref(),
                    author.as_deref(),
                    subject.as_deref(),
                    creator.as_deref(),
                    producer.as_deref(),
                    &target,
                )?;
                println!("Updated metadata -> {}", target.display());
                if show {
                    ops::show_metadata(&target)?;
                }
            }
        }
    }

    Ok(())
}
