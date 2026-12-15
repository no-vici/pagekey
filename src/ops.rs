use anyhow::{bail, Context, Result};
use lopdf::{Document, Object, ObjectId};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

/// Save Document atomically via a temporary file in the same directory.
fn save_document_safely(doc: &mut Document, output: &Path) -> Result<()> {
    if let Some(parent) = output.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)
                .with_context(|| format!("Failed to create directory '{}'", parent.display()))?;
        }
    }

    let file_name = output
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("output.pdf");
    let temp_path = output.with_file_name(format!(".{}.{}.tmp", file_name, std::process::id()));

    doc.save(&temp_path)
        .with_context(|| format!("Failed to write temporary PDF '{}'", temp_path.display()))?;

    #[cfg(windows)]
    if output.exists() {
        let _ = fs::remove_file(output);
    }

    fs::rename(&temp_path, output).with_context(|| {
        let _ = fs::remove_file(&temp_path);
        format!("Failed to move temporary file to '{}'", output.display())
    })?;

    Ok(())
}

/// Parse 1-based page selection expression (e.g., "1-3,5,7-end").
pub fn parse_page_spec(spec: &str, max_pages: u32) -> Result<Vec<u32>> {
    if max_pages == 0 {
        bail!("PDF document has 0 pages.");
    }
    let mut result = Vec::new();
    for part in spec.split(',') {
        let token = part.trim();
        if token.is_empty() {
            continue;
        }
        if let Some((start_str, end_str)) = token.split_once('-') {
            let start: u32 = if start_str.trim().is_empty() {
                1
            } else {
                start_str
                    .trim()
                    .parse()
                    .with_context(|| format!("Invalid start page number: '{}'", start_str))?
            };
            let end: u32 = if end_str.trim().eq_ignore_ascii_case("end") || end_str.trim().is_empty() {
                max_pages
            } else {
                end_str
                    .trim()
                    .parse()
                    .with_context(|| format!("Invalid end page number: '{}'", end_str))?
            };

            if start == 0 || end == 0 || start > max_pages || end > max_pages {
                bail!("Page range '{}' exceeds total pages ({})", token, max_pages);
            }

            if start <= end {
                result.extend(start..=end);
            } else {
                result.extend((end..=start).rev());
            }
        } else {
            let page: u32 = token
                .parse()
                .with_context(|| format!("Invalid page number: '{}'", token))?;
            if page == 0 || page > max_pages {
                bail!("Page {} exceeds total pages ({})", page, max_pages);
            }
            result.push(page);
        }
    }
    Ok(result)
}

/// Split "<file.pdf>:<range>" into (PathBuf, Option<String>).
pub fn parse_input_arg(arg: &str) -> (PathBuf, Option<String>) {
    if let Some((path_part, spec_part)) = arg.rsplit_once(':') {
        let p = Path::new(path_part);
        if !path_part.is_empty() && p.exists() {
            return (p.to_path_buf(), Some(spec_part.to_string()));
        }
    }
    (PathBuf::from(arg), None)
}

/// Merge multiple PDF files (or selected page ranges) into a single PDF.
pub fn merge_pdfs(inputs: &[(PathBuf, Option<Vec<u32>>)], output: &Path) -> Result<()> {
    if inputs.is_empty() {
        bail!("No input PDF files provided.");
    }

    let mut max_id = 1;
    let mut documents_pages: Vec<(ObjectId, Object)> = Vec::new();
    let mut documents_objects: BTreeMap<ObjectId, Object> = BTreeMap::new();
    let mut document = Document::with_version("1.5");

    for (path, page_filter) in inputs {
        let mut doc = Document::load(path)
            .with_context(|| format!("Failed to open PDF '{}'", path.display()))?;

        let total = doc.get_pages().len() as u32;
        let selected_nums: Vec<u32> = match page_filter {
            Some(nums) => nums.clone(),
            None => (1..=total).collect(),
        };

        doc.renumber_objects_with(max_id);
        max_id = doc.max_id + 1;

        let renumbered_all = doc.get_pages();
        for num in selected_nums {
            let Some(&pid) = renumbered_all.get(&num) else {
                bail!("Page {} not found in '{}'", num, path.display());
            };
            let mut obj = doc
                .get_object(pid)
                .with_context(|| format!("Failed to read page {} in '{}'", num, path.display()))?
                .clone();
            if let Ok(dict) = obj.as_dict_mut() {
                if !dict.has(b"MediaBox") {
                    let mut cur_parent = dict.get(b"Parent").ok().and_then(|o| o.as_reference().ok());
                    while let Some(parent_id) = cur_parent {
                        if let Ok(Object::Dictionary(pdict)) = doc.get_object(parent_id) {
                            if let Ok(mb) = pdict.get(b"MediaBox") {
                                dict.set("MediaBox", mb.clone());
                                break;
                            }
                            cur_parent = pdict.get(b"Parent").ok().and_then(|o| o.as_reference().ok());
                        } else {
                            break;
                        }
                    }
                }
            }
            // Allocate a fresh ObjectId per page entry so duplicated pages (e.g. `1,1`) stay independent
            let unique_pid: ObjectId = (max_id, 0);
            max_id += 1;
            documents_pages.push((unique_pid, obj));
        }
        documents_objects.extend(doc.objects);
    }

    let mut catalog_object: Option<(ObjectId, Object)> = None;
    let mut pages_object: Option<(ObjectId, Object)> = None;

    for (object_id, object) in documents_objects.iter() {
        match object.type_name().unwrap_or("") {
            "Catalog" => {
                catalog_object = Some((
                    catalog_object.map(|(id, _)| id).unwrap_or(*object_id),
                    object.clone(),
                ));
            }
            "Pages" => {
                if let Ok(dictionary) = object.as_dict() {
                    let mut dictionary = dictionary.clone();
                    if let Some((_, ref existing)) = pages_object {
                        if let Ok(old_dict) = existing.as_dict() {
                            dictionary.extend(old_dict);
                        }
                    }
                    pages_object = Some((
                        pages_object.map(|(id, _)| id).unwrap_or(*object_id),
                        Object::Dictionary(dictionary),
                    ));
                }
            }
            "Page" | "Outlines" | "Outline" => {}
            _ => {
                document.objects.insert(*object_id, object.clone());
            }
        }
    }

    let Some((pages_id, pages_obj)) = pages_object else {
        bail!("No valid Pages node found in PDF document.");
    };
    let Some((catalog_id, catalog_obj)) = catalog_object else {
        bail!("No valid Catalog node found in PDF document.");
    };

    for (object_id, object) in &documents_pages {
        if let Ok(dictionary) = object.as_dict() {
            let mut dictionary = dictionary.clone();
            dictionary.set("Parent", pages_id);
            document
                .objects
                .insert(*object_id, Object::Dictionary(dictionary));
        }
    }

    if let Ok(dictionary) = pages_obj.as_dict() {
        let mut dictionary = dictionary.clone();
        dictionary.set("Count", documents_pages.len() as u32);
        dictionary.set(
            "Kids",
            documents_pages
                .iter()
                .map(|(id, _)| Object::Reference(*id))
                .collect::<Vec<_>>(),
        );
        document
            .objects
            .insert(pages_id, Object::Dictionary(dictionary));
    }

    if let Ok(dictionary) = catalog_obj.as_dict() {
        let mut dictionary = dictionary.clone();
        dictionary.set("Pages", pages_id);
        dictionary.remove(b"Outlines");
        document
            .objects
            .insert(catalog_id, Object::Dictionary(dictionary));
    }

    document.trailer.set("Root", catalog_id);
    document.max_id = max_id;
    document.renumber_objects();
    document.adjust_zero_pages();

    save_document_safely(&mut document, output)
}

/// Extract specified page ranges into a new PDF file.
pub fn split_pdf(input: &Path, pages_spec: &str, output: &Path) -> Result<()> {
    let doc = Document::load(input)
        .with_context(|| format!("Failed to open PDF '{}'", input.display()))?;
    let max_pages = doc.get_pages().len() as u32;
    let selected = parse_page_spec(pages_spec, max_pages)?;
    merge_pdfs(&[(input.to_path_buf(), Some(selected))], output)
}

/// Split each page into an individual PDF file (<stem>_001.pdf, <stem>_002.pdf...).
pub fn burst_pdf(input: &Path, out_dir: &Path) -> Result<usize> {
    let doc = Document::load(input)
        .with_context(|| format!("Failed to open PDF '{}'", input.display()))?;
    let max_pages = doc.get_pages().len() as u32;
    fs::create_dir_all(out_dir)
        .with_context(|| format!("Failed to create directory '{}'", out_dir.display()))?;

    let stem = input
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("page");

    for page_num in 1..=max_pages {
        let out_file = out_dir.join(format!("{}_{:03}.pdf", stem, page_num));
        merge_pdfs(&[(input.to_path_buf(), Some(vec![page_num]))], &out_file)?;
    }
    Ok(max_pages as usize)
}

/// Delete specified pages from a PDF file.
pub fn delete_pages(input: &Path, pages_spec: &str, output: &Path) -> Result<()> {
    let doc = Document::load(input)
        .with_context(|| format!("Failed to open PDF '{}'", input.display()))?;
    let max_pages = doc.get_pages().len() as u32;
    let to_delete = parse_page_spec(pages_spec, max_pages)?;
    let keep: Vec<u32> = (1..=max_pages)
        .filter(|p| !to_delete.contains(p))
        .collect();

    if keep.is_empty() {
        bail!("Cannot delete all pages from the document.");
    }
    merge_pdfs(&[(input.to_path_buf(), Some(keep))], output)
}

/// Rotate pages clockwise by 90, 180, or 270 degrees.
pub fn rotate_pages(
    input: &Path,
    degrees: i64,
    pages_spec: Option<&str>,
    output: &Path,
) -> Result<()> {
    if !matches!(degrees.rem_euclid(360), 0 | 90 | 180 | 270) {
        bail!("Rotation angle must be a multiple of 90 degrees (90, 180, 270).");
    }

    let mut doc = Document::load(input)
        .with_context(|| format!("Failed to open PDF '{}'", input.display()))?;
    let pages = doc.get_pages();
    let max_pages = pages.len() as u32;

    let targets: Vec<u32> = match pages_spec {
        Some(spec) => parse_page_spec(spec, max_pages)?,
        None => (1..=max_pages).collect(),
    };

    for page_num in targets {
        if let Some(&page_id) = pages.get(&page_num) {
            if let Ok(Object::Dictionary(ref mut dict)) = doc.get_object_mut(page_id) {
                let current_rot = dict
                    .get(b"Rotate")
                    .and_then(|o| o.as_i64())
                    .unwrap_or(0);
                let new_rot = (current_rot + degrees).rem_euclid(360);
                dict.set("Rotate", Object::Integer(new_rot));
            }
        }
    }

    save_document_safely(&mut doc, output)
}

/// Đọc và hiển thị Metadata (Title, Author, Subject, Creator, Producer)
pub fn show_metadata(input: &Path) -> Result<()> {
    let doc = Document::load(input)
        .with_context(|| format!("Không thể mở tệp PDF '{}'", input.display()))?;
    println!("File: {} ({} trang)", input.display(), doc.get_pages().len());
    let Ok(info_id) = doc.trailer.get(b"Info").and_then(|o| o.as_reference()) else {
        println!("(Không có Info dictionary)");
        return Ok(());
    };
    let Ok(Object::Dictionary(dict)) = doc.get_object(info_id) else {
        return Ok(());
    };
    for key in ["Title", "Author", "Subject", "Keywords", "Creator", "Producer"] {
        if let Ok(val) = dict.get(key.as_bytes()) {
            let text = match val {
                Object::String(bytes, _) => String::from_utf8_lossy(bytes).into_owned(),
                other => format!("{:?}", other),
            };
            println!("  {:<10}: {}", key, text);
        }
    }
    Ok(())
}

/// Cập nhật Metadata của PDF
pub fn update_metadata(
    input: &Path,
    title: Option<&str>,
    author: Option<&str>,
    subject: Option<&str>,
    creator: Option<&str>,
    producer: Option<&str>,
    output: &Path,
) -> Result<()> {
    let mut doc = Document::load(input)
        .with_context(|| format!("Không thể mở tệp PDF '{}'", input.display()))?;
    let info_id = match doc.trailer.get(b"Info").and_then(|o| o.as_reference()) {
        Ok(id) => id,
        Err(_) => {
            let new_id = doc.add_object(lopdf::Dictionary::new());
            doc.trailer.set("Info", Object::Reference(new_id));
            new_id
        }
    };
    if let Ok(Object::Dictionary(ref mut dict)) = doc.get_object_mut(info_id) {
        if let Some(v) = title {
            dict.set("Title", Object::string_literal(v));
        }
        if let Some(v) = author {
            dict.set("Author", Object::string_literal(v));
        }
        if let Some(v) = subject {
            dict.set("Subject", Object::string_literal(v));
        }
        if let Some(v) = creator {
            dict.set("Creator", Object::string_literal(v));
        }
        if let Some(v) = producer {
            dict.set("Producer", Object::string_literal(v));
        }
    }

    save_document_safely(&mut doc, output)
}

#[cfg(test)]
mod tests {
    use super::*;
    use lopdf::{dictionary, Stream};

    fn create_dummy_pdf(path: &Path, num_pages: u32) {
        let mut doc = Document::with_version("1.5");
        let pages_id = doc.new_object_id();
        let mut kids = Vec::new();

        for _ in 0..num_pages {
            let content_id = doc.add_object(Stream::new(dictionary! {}, vec![]));
            let page_id = doc.add_object(dictionary! {
                "Type" => "Page",
                "Parent" => pages_id,
                "MediaBox" => vec![0.into(), 0.into(), 595.into(), 842.into()],
                "Contents" => content_id,
            });
            kids.push(page_id.into());
        }

        doc.objects.insert(
            pages_id,
            Object::Dictionary(dictionary! {
                "Type" => "Pages",
                "Kids" => kids,
                "Count" => num_pages,
            }),
        );

        let catalog_id = doc.add_object(dictionary! {
            "Type" => "Catalog",
            "Pages" => pages_id,
        });
        doc.trailer.set("Root", catalog_id);
        doc.save(path).expect("failed to save dummy pdf");
    }

    #[test]
    fn test_page_spec_parsing() {
        assert_eq!(parse_page_spec("1-3,5,7-end", 8).unwrap(), vec![1, 2, 3, 5, 7, 8]);
        assert_eq!(parse_page_spec("4-2", 5).unwrap(), vec![4, 3, 2]);
        assert!(parse_page_spec("0-2", 5).is_err());
        assert!(parse_page_spec("1-10", 5).is_err());
    }

    #[test]
    fn test_merge_split_delete_rotate_meta() {
        let dir = std::env::temp_dir().join(format!("pagekey_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();

        let pdf_a = dir.join("a.pdf");
        let pdf_b = dir.join("b.pdf");
        let merged = dir.join("merged.pdf");
        let deleted = dir.join("deleted.pdf");
        let rotated = dir.join("rotated.pdf");

        create_dummy_pdf(&pdf_a, 3);
        create_dummy_pdf(&pdf_b, 2);

        // Merge with duplicated page (a.pdf:1,1-3 + b.pdf = 6 pages)
        merge_pdfs(&[(pdf_a, Some(vec![1, 1, 2, 3])), (pdf_b, None)], &merged).unwrap();
        assert_eq!(Document::load(&merged).unwrap().get_pages().len(), 6);

        // Delete pages 2 and 4 -> 4 pages remaining
        delete_pages(&merged, "2,4", &deleted).unwrap();
        assert_eq!(Document::load(&deleted).unwrap().get_pages().len(), 4);

        // Rotate trang 1 thêm 90 độ
        rotate_pages(&deleted, 90, Some("1"), &rotated).unwrap();
        let rot_doc = Document::load(&rotated).unwrap();
        let p1_id = *rot_doc.get_pages().get(&1).unwrap();
        let rot_val = rot_doc
            .get_object(p1_id)
            .unwrap()
            .as_dict()
            .unwrap()
            .get(b"Rotate")
            .unwrap()
            .as_i64()
            .unwrap();
        assert_eq!(rot_val, 90);

        // Update metadata
        update_metadata(
            &rotated,
            Some("Test Book"),
            None,
            None,
            None,
            Some("pagekey"),
            &rotated,
        )
        .unwrap();
        let meta_doc = Document::load(&rotated).unwrap();
        let info_id = meta_doc.trailer.get(b"Info").unwrap().as_reference().unwrap();
        let info_dict = meta_doc.get_object(info_id).unwrap().as_dict().unwrap();
        assert_eq!(info_dict.get(b"Producer").unwrap().as_str().unwrap(), b"pagekey");

        let _ = fs::remove_dir_all(&dir);
    }
}
