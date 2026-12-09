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
    /// Ghép nhiều file PDF (hỗ trợ dải trang: file.pdf:2-end)
    Merge {
        /// Danh sách file PDF đầu vào (ví dụ: front.pdf book.pdf:2-end back.pdf)
        #[arg(required = true)]
        inputs: Vec<String>,

        /// Đường dẫn tệp PDF đầu ra
        #[arg(short, long)]
        output: PathBuf,
    },

    /// Rút trích một hoặc nhiều dải trang ra file PDF mới
    Split {
        /// Tệp PDF nguồn
        input: PathBuf,

        /// Dải trang cần lấy (ví dụ: 1-5,8,10-end)
        #[arg(short, long)]
        pages: String,

        /// Đường dẫn tệp PDF đầu ra
        #[arg(short, long)]
        output: PathBuf,
    },

    /// Tách từng trang PDF thành các file riêng lẻ
    Burst {
        /// Tệp PDF nguồn
        input: PathBuf,

        /// Thư mục lưu các trang đã tách
        #[arg(short, long, default_value = "./pages")]
        out_dir: PathBuf,
    },

    /// Xóa các trang chỉ định khỏi file PDF
    Delete {
        /// Tệp PDF nguồn
        input: PathBuf,

        /// Dải trang cần xóa (ví dụ: 1,4,10-12)
        #[arg(short, long)]
        pages: String,

        /// Đường dẫn tệp PDF đầu ra
        #[arg(short, long)]
        output: PathBuf,
    },

    /// Xoay trang PDF (90, 180, 270 độ)
    Rotate {
        /// Tệp PDF nguồn
        input: PathBuf,

        /// Góc xoay theo chiều kim đồng hồ (90, 180, 270)
        #[arg(short, long)]
        deg: i64,

        /// Dải trang cần xoay (bỏ trống nếu xoay toàn bộ tài liệu)
        #[arg(short, long)]
        pages: Option<String>,

        /// Đường dẫn tệp PDF đầu ra
        #[arg(short, long)]
        output: PathBuf,
    },

    /// Xem hoặc chỉnh sửa Metadata của file PDF
    Meta {
        /// Tệp PDF nguồn
        input: PathBuf,

        /// Hiển thị thông tin metadata hiện tại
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

        /// Đường dẫn tệp PDF đầu ra (mặc định ghi đè lên file gốc nếu không chỉ định)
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
                            .with_context(|| format!("Không thể mở tệp PDF '{}'", path.display()))?;
                        let max = doc.get_pages().len() as u32;
                        Some(ops::parse_page_spec(&spec, max)?)
                    }
                    None => None,
                };
                parsed_inputs.push((path, pages));
            }
            ops::merge_pdfs(&parsed_inputs, &output)?;
            println!("Đã ghép thành công -> {}", output.display());
        }

        Commands::Split { input, pages, output } => {
            ops::split_pdf(&input, &pages, &output)?;
            println!("Đã tách trang -> {}", output.display());
        }

        Commands::Burst { input, out_dir } => {
            let count = ops::burst_pdf(&input, &out_dir)?;
            println!("Đã tách {} trang vào thư mục '{}'", count, out_dir.display());
        }

        Commands::Delete { input, pages, output } => {
            ops::delete_pages(&input, &pages, &output)?;
            println!("Đã xóa trang -> {}", output.display());
        }

        Commands::Rotate {
            input,
            deg,
            pages,
            output,
        } => {
            ops::rotate_pages(&input, deg, pages.as_deref(), &output)?;
            println!("Đã xoay trang -> {}", output.display());
        }

        Commands::Meta {
            input,
            show: _,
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
                println!("Đã cập nhật metadata -> {}", target.display());
            }
        }
    }

    Ok(())
}
