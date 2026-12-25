//! Documents and pictures that the user adds to a chat or a project.
//!
//! A document becomes plain text, so every model can read it. If it is longer than the model's
//! memory, only the parts that fit the question are sent. A picture is made smaller and is sent as
//! it is, to models that can see.

use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    fs,
    io::{Cursor, Read},
    path::Path,
};

/// Bigger files are refused, because reading them could fill the RAM.
const BIGGEST: u64 = 60_000_000;
/// The longest side of a picture. Models make pictures smaller than this anyway.
const PIXELS: u32 = 1344;
/// The length of a passage, in characters.
const PASSAGE: usize = 900;

pub const PICTURES: [&str; 6] = ["png", "jpg", "jpeg", "webp", "gif", "bmp"];
/// Shown by the file window. Other text files work too.
pub const DOCUMENTS: [&str; 30] = [
    "pdf", "docx", "odt", "pptx", "txt", "md", "csv", "json", "html", "xml", "yaml", "toml", "log",
    "rs", "py", "js", "ts", "java", "c", "h", "cpp", "cs", "go", "php", "rb", "sh", "sql", "css",
    "tex", "srt",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Document,
    Picture,
}

/// A file that belongs to a message or a project. A copy is kept with the chats.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Attachment {
    /// The name that the user knows.
    pub name: String,
    pub kind: Kind,
    /// The name of the copy in the folder `files`.
    pub file: String,
    /// How many tokens a document has, roughly.
    #[serde(default)]
    pub tokens: usize,
}

/// A file that was read and is ready to be saved.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Contents {
    pub kind: Kind,
    pub data: Vec<u8>,
    pub tokens: usize,
}

impl Contents {
    pub fn extension(&self) -> &'static str {
        match self.kind {
            Kind::Document => "txt",
            Kind::Picture => "jpg",
        }
    }
}

/// Reads a file. The error is a sentence for the user.
pub fn read(path: &Path) -> Result<Contents, String> {
    let info = fs::metadata(path).map_err(|e| e.to_string())?;
    if info.is_dir() {
        return Err("This is a folder. Pick the files in it.".into());
    }
    if info.len() > BIGGEST {
        return Err("It is bigger than 60 MB.".into());
    }
    let data = fs::read(path).map_err(|e| e.to_string())?;
    let extension = path
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    if PICTURES.contains(&extension.as_str()) {
        return Ok(Contents {
            kind: Kind::Picture,
            data: picture(&data).ok_or("The picture could not be read.")?,
            tokens: 0,
        });
    }
    let text = match extension.as_str() {
        "pdf" => pdf(&data)?,
        "docx" => office(&data, |name| name == "word/document.xml")?,
        "odt" => office(&data, |name| name == "content.xml")?,
        "pptx" => office(&data, |name| {
            name.starts_with("ppt/slides/slide") && name.ends_with(".xml")
        })?,
        "doc" | "ppt" | "xls" => {
            return Err("This is an old Office file. Save it as DOCX, PPTX or CSV first.".into());
        }
        "xlsx" | "ods" => return Err("Save the table as CSV first, then add it again.".into()),
        "heic" | "heif" | "avif" | "tif" | "tiff" => {
            return Err("Save the picture as JPG or PNG first, then add it again.".into());
        }
        _ => plain(&data).ok_or("This kind of file can't be read.")?,
    };
    let text = tidy(&text);
    if text.is_empty() {
        return Err(if extension == "pdf" {
            "It has no text, so it is probably a scan. Take a picture of the page and add that to a \
             model that can see."
                .into()
        } else {
            "There is no text in it.".into()
        });
    }
    Ok(Contents {
        kind: Kind::Document,
        tokens: tokens(&text),
        data: text.into_bytes(),
    })
}

/// Makes a picture small enough and turns it into a JPEG.
fn picture(data: &[u8]) -> Option<Vec<u8>> {
    use image::{
        DynamicImage, ImageDecoder, ImageReader, Rgb, RgbImage, codecs::jpeg::JpegEncoder,
    };
    let mut decoder = ImageReader::new(Cursor::new(data))
        .with_guessed_format()
        .ok()?
        .into_decoder()
        .ok()?;
    // Phones save photos sideways and only write down how to turn them.
    let turn = decoder.orientation().ok()?;
    let mut picture = DynamicImage::from_decoder(decoder).ok()?;
    picture.apply_orientation(turn);
    if picture.width().max(picture.height()) > PIXELS {
        picture = picture.resize(PIXELS, PIXELS, image::imageops::FilterType::Triangle);
    }
    // JPEG has no transparency, so the picture is put on white paper.
    let source = picture.into_rgba8();
    let mut flat = RgbImage::new(source.width(), source.height());
    for (to, from) in flat.pixels_mut().zip(source.pixels()) {
        let [r, g, b, a] = from.0.map(u32::from);
        let mix = |c: u32| ((c * a + 255 * (255 - a)) / 255) as u8;
        *to = Rgb([mix(r), mix(g), mix(b)]);
    }
    let mut jpeg = Vec::new();
    flat.write_with_encoder(JpegEncoder::new_with_quality(&mut jpeg, 88))
        .ok()?;
    Some(jpeg)
}

fn pdf(data: &[u8]) -> Result<String, String> {
    // Damaged files can make the library panic, which must not end the app.
    let result = std::panic::catch_unwind(|| pdf_extract::extract_text_from_mem(data));
    match result {
        Ok(Ok(text)) => Ok(text.lines().map(turn_around).collect::<Vec<_>>().join("\n")),
        Ok(Err(e)) if e.to_string().to_lowercase().contains("crypt") => {
            Err("The PDF is protected with a password.".into())
        }
        _ => Err("The PDF could not be read. It may be damaged.".into()),
    }
}

/// PDFs often store Arabic, Persian and Urdu the way it looks on paper: with a special shape for
/// each place in a word, and from left to right. This brings back normal text.
fn turn_around(line: &str) -> String {
    use unicode_normalization::UnicodeNormalization;
    let is_shape = |c: char| matches!(c, '\u{fb50}'..='\u{fdff}' | '\u{fe70}'..='\u{fefc}');
    let shapes = line.chars().filter(|c| is_shape(*c)).count();
    let others = line.chars().filter(|c| c.is_alphabetic()).count() - shapes;
    if shapes == 0 || others > shapes {
        return line.to_owned();
    }
    let mut turned: Vec<char> = line.chars().rev().collect();
    // Numbers and foreign words are written from left to right in between.
    let normal = |c: &char| c.is_ascii_alphanumeric() || c.is_numeric();
    let mut start = 0;
    while start < turned.len() {
        let run = |from: usize, f: &dyn Fn(&char) -> bool| {
            turned[from..].iter().take_while(|c| f(c)).count()
        };
        let mut end = start + run(start, &normal);
        // A dot or comma inside of a number belongs to it.
        while end > start
            && turned.get(end).is_some_and(|c| ".,:/".contains(*c))
            && turned.get(end + 1).is_some_and(normal)
        {
            end += 1 + run(end + 1, &normal);
        }
        turned[start..end].reverse();
        start = end.max(start + 1);
    }
    turned.into_iter().nfkc().collect()
}

/// Text files. Windows programs often use other encodings than UTF-8.
fn plain(data: &[u8]) -> Option<String> {
    if let Some(rest) = data.strip_prefix(&[0xff, 0xfe]) {
        let units: Vec<u16> = rest
            .as_chunks()
            .0
            .iter()
            .map(|pair| u16::from_le_bytes(*pair))
            .collect();
        return Some(String::from_utf16_lossy(&units));
    }
    let data = data.strip_prefix(&[0xef, 0xbb, 0xbf]).unwrap_or(data);
    if data.contains(&0) {
        return None;
    }
    Some(match std::str::from_utf8(data) {
        Ok(text) => text.to_owned(),
        // The first 256 characters of Unicode are the old western encoding.
        Err(_) => data.iter().map(|b| char::from(*b)).collect(),
    })
}

/// Office files are ZIP archives with XML inside.
fn office(data: &[u8], wanted: impl Fn(&str) -> bool) -> Result<String, String> {
    let damaged = || "The file could not be read. It may be damaged.".to_owned();
    let mut archive = zip::ZipArchive::new(Cursor::new(data)).map_err(|_| damaged())?;
    let mut names: Vec<String> = archive
        .file_names()
        .flatten()
        .filter(|n| wanted(n))
        .map(std::borrow::Cow::into_owned)
        .collect();
    // slide2 comes before slide10.
    names.sort_by_key(|n| (n.len(), n.clone()));
    let mut text = String::new();
    for name in names {
        let file = archive.by_name(&name).map_err(|_| damaged())?;
        let mut xml = Vec::new();
        file.take(BIGGEST)
            .read_to_end(&mut xml)
            .map_err(|_| damaged())?;
        text.push_str(&xml_text(&xml).ok_or_else(damaged)?);
        text.push_str("\n\n");
    }
    Ok(text)
}

/// The words in the XML of Word, LibreOffice and PowerPoint, with a new line for each paragraph.
fn xml_text(xml: &[u8]) -> Option<String> {
    use quick_xml::{Reader, events::Event};
    let mut reader = Reader::from_reader(xml);
    let mut text = String::new();
    let mut buffer = Vec::new();
    // Office writes words only inside <w:t> or <a:t>, LibreOffice in <text:p> and <text:h>.
    let mut inside = 0usize;
    let holds_words = |name: &str| matches!(name, "w:t" | "a:t" | "text:p" | "text:h");
    loop {
        match reader.read_event_into(&mut buffer).ok()? {
            Event::Start(tag) if holds_words(tag.name().as_ref()) => inside += 1,
            Event::End(tag) => {
                let name = tag.name();
                if holds_words(name.as_ref()) {
                    inside = inside.saturating_sub(1);
                }
                match name.as_ref() {
                    "w:p" | "a:p" | "text:p" | "text:h" => text.push('\n'),
                    "w:tc" | "a:tc" | "table:table-cell" => {
                        // Cells of a table stay on one line.
                        text.truncate(text.trim_end().len());
                        text.push_str(" | ");
                    }
                    "w:tr" | "a:tr" | "table:table-row" => text.push('\n'),
                    _ => {}
                }
            }
            Event::Empty(tag) => match tag.name().as_ref() {
                "w:tab" | "text:tab" => text.push('\t'),
                "w:br" | "a:br" | "text:line-break" => text.push('\n'),
                "text:s" => text.push(' '),
                _ => {}
            },
            Event::Text(words) if inside > 0 => text.push_str(&words),
            Event::GeneralRef(name) if inside > 0 => {
                if let Ok(Some(c)) = name.resolve_char_ref() {
                    text.push(c);
                } else {
                    text.push_str(match name.as_ref() {
                        "amp" => "&",
                        "lt" => "<",
                        "gt" => ">",
                        "quot" => "\"",
                        "apos" => "'",
                        _ => "",
                    });
                }
            }
            Event::Eof => return Some(text),
            _ => {}
        }
        buffer.clear();
    }
}

/// Removes spaces at the end of lines and more than one empty line in a row.
fn tidy(text: &str) -> String {
    let mut result = String::with_capacity(text.len());
    let mut empty = 0;
    for line in text.lines() {
        let line = line.trim_end();
        empty = if line.is_empty() { empty + 1 } else { 0 };
        if empty < 2 {
            result.push_str(&line.replace('\0', ""));
            result.push('\n');
        }
    }
    result.trim().to_owned()
}

/// Roughly how many tokens a text has. English has about four letters for each, other scripts
/// need more tokens.
pub fn tokens(text: &str) -> usize {
    let plain = text.bytes().filter(u8::is_ascii).count();
    let other = text.chars().filter(|c| !c.is_ascii()).count();
    plain.div_ceil(4) + other
}

/// What the model gets to read, and what the user should know about it.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Reading {
    pub text: String,
    pub note: Option<String>,
}

/// Puts the documents into a text of at most `limit` tokens. If they are longer, the passages that
/// fit the question best are used.
pub fn select(question: &str, documents: &[(String, String)], limit: usize) -> Reading {
    let all: usize = documents.iter().map(|(_, text)| tokens(text)).sum();
    if documents.is_empty() {
        return Reading::default();
    }
    if all <= limit {
        let parts = documents
            .iter()
            .map(|(name, text)| format!("<file name=\"{name}\">\n{text}\n</file>\n\n"));
        return Reading {
            text: parts.collect(),
            note: None,
        };
    }

    let passages: Vec<(usize, &str)> = documents
        .iter()
        .enumerate()
        .flat_map(|(i, (_, text))| split(text).into_iter().map(move |p| (i, p)))
        .collect();
    let texts: Vec<&str> = passages.iter().map(|(_, p)| *p).collect();
    let mut left = limit;
    let mut chosen: Vec<usize> = Vec::new();
    for i in order(question, &texts) {
        let size = tokens(passages[i].1) + 12;
        if size <= left {
            left -= size;
            chosen.push(i);
        }
        if left < 40 {
            break;
        }
    }
    chosen.sort_unstable();

    let mut text = String::new();
    for (i, (name, _)) in documents.iter().enumerate() {
        let mine: Vec<&str> = chosen
            .iter()
            .filter(|c| passages[**c].0 == i)
            .map(|c| passages[*c].1)
            .collect();
        if !mine.is_empty() {
            text.push_str(&format!(
                "<file name=\"{name}\" note=\"only some parts\">\n{}\n</file>\n\n",
                mine.join("\n[…]\n")
            ));
        }
    }
    Reading {
        text,
        note: Some(format!(
            "Read {} of {} parts of your files",
            chosen.len(),
            passages.len()
        )),
    }
}

/// Splits a text into passages, at the end of a paragraph, a line or a sentence if possible.
fn split(text: &str) -> Vec<&str> {
    let mut passages = Vec::new();
    let mut rest = text.trim();
    while !rest.is_empty() {
        let Some((limit, _)) = rest.char_indices().nth(PASSAGE) else {
            passages.push(rest);
            break;
        };
        let piece = &rest[..limit];
        let cut = ["\n\n", "\n", ". ", " "]
            .iter()
            .find_map(|end| {
                piece
                    .rfind(end)
                    .map(|i| i + end.len())
                    .filter(|i| *i > limit / 2)
            })
            .unwrap_or(limit);
        passages.push(rest[..cut].trim());
        rest = rest[cut..].trim_start();
    }
    passages
}

fn words(text: &str) -> Vec<String> {
    const COMMON: [&str; 36] = [
        "the", "and", "for", "are", "was", "were", "with", "that", "this", "from", "what", "which",
        "who", "how", "does", "did", "can", "you", "your", "about", "tell", "please", "have",
        "has", "file", "document", "is", "it", "of", "in", "on", "to", "an", "me", "do", "explain",
    ];
    text.to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| w.chars().count() > 1 && !COMMON.contains(w))
        // "cells" should also find "cell".
        .map(|w| {
            w.strip_suffix('s')
                .filter(|s| s.len() > 2)
                .unwrap_or(w)
                .to_owned()
        })
        .collect()
}

/// The passages, best first. This is BM25, which most search engines use.
fn order(question: &str, passages: &[&str]) -> Vec<usize> {
    let question = words(question);
    let counted: Vec<(usize, HashMap<String, usize>)> = passages
        .iter()
        .map(|p| {
            let mut count = HashMap::new();
            let all = words(p);
            for word in &all {
                *count.entry(word.clone()).or_insert(0) += 1;
            }
            (all.len(), count)
        })
        .collect();
    let average =
        counted.iter().map(|(n, _)| *n).sum::<usize>() as f64 / counted.len().max(1) as f64;
    let score = |(length, count): &(usize, HashMap<String, usize>)| -> f64 {
        question
            .iter()
            .map(|word| {
                let times = count.get(word).copied().unwrap_or(0) as f64;
                let with = counted.iter().filter(|(_, c)| c.contains_key(word)).count() as f64;
                let rare = (1.0 + (counted.len() as f64 - with + 0.5) / (with + 0.5)).ln();
                rare * times * 2.2
                    / (times + 1.2 * (0.25 + 0.75 * *length as f64 / average.max(1.0)))
            })
            .sum()
    };
    let scores: Vec<f64> = counted.iter().map(score).collect();
    let mut best: Vec<usize> = (0..passages.len()).filter(|i| scores[*i] > 0.0).collect();
    best.sort_by(|a, b| scores[*b].total_cmp(&scores[*a]));
    // The rest is spread over the whole text, starting with the beginning. This is what a question
    // like "What is this about?" needs.
    let mut rest: Vec<usize> = (0..passages.len()).filter(|i| scores[*i] <= 0.0).collect();
    rest.sort_by_key(|i| (i.reverse_bits(), *i));
    if best.is_empty() {
        return rest;
    }
    // The beginning says what the document is.
    if let Some(first) = rest.iter().position(|i| *i == 0) {
        best.insert(1.min(best.len()), rest.remove(first));
    }
    best.extend(rest);
    best
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn save(name: &str, data: &[u8]) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("pista-files-{}", crate::store::new_id()));
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join(name);
        fs::write(&path, data).unwrap();
        path
    }

    fn text(path: &Path) -> String {
        String::from_utf8(read(path).unwrap().data).unwrap()
    }

    fn archive(name: &str, xml: &str) -> Vec<u8> {
        let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
        zip.start_file(name, zip::write::SimpleFileOptions::default())
            .unwrap();
        zip.write_all(xml.as_bytes()).unwrap();
        zip.finish().unwrap().into_inner()
    }

    #[test]
    fn text_files_in_any_encoding() {
        assert_eq!(
            text(&save("a.txt", "سلام  \n\n\n\nHi".as_bytes())),
            "سلام\n\nHi"
        );
        assert_eq!(text(&save("a.csv", b"caf\xe9;1")), "café;1");
        assert_eq!(text(&save("a.txt", b"\xff\xfeH\0i\0")), "Hi");
        assert!(
            read(&save("a.exe", b"MZ\0\0"))
                .unwrap_err()
                .contains("can't be read")
        );
        assert!(
            read(&save("a.txt", b"  \n "))
                .unwrap_err()
                .contains("no text")
        );
        assert!(read(&save("a.xlsx", b"PK")).unwrap_err().contains("CSV"));
        assert!(read(&std::env::temp_dir()).unwrap_err().contains("folder"));
    }

    #[test]
    fn word_and_libreoffice_files() {
        let word = "<w:document><w:p><w:r><w:t>Tom &amp; Jerry&#8217;s</w:t></w:r><w:r><w:tab/><w:t xml:space=\"preserve\"> plan</w:t></w:r></w:p>\
                    <w:tbl><w:tr><w:tc><w:p><w:r><w:t>A</w:t></w:r></w:p></w:tc><w:tc><w:p><w:r><w:t>B</w:t></w:r></w:p></w:tc></w:tr></w:tbl><w:instrText>HIDDEN</w:instrText></w:document>";
        let path = save("a.docx", &archive("word/document.xml", word));
        assert_eq!(text(&path), "Tom & Jerry’s\t plan\nA | B |");
        let odt = "<office:text><text:h>Title</text:h><text:p>One<text:s/><text:span>two</text:span></text:p></office:text>";
        let path = save("a.odt", &archive("content.xml", odt));
        assert_eq!(text(&path), "Title\nOne two");
        assert!(
            read(&save("a.docx", b"nonsense"))
                .unwrap_err()
                .contains("damaged")
        );
    }

    #[test]
    fn pdf_files() {
        let stream = "BT /F1 12 Tf 72 700 Td (Hello from a PDF) Tj ET";
        let objects = [
            "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R /Resources << /Font << /F1 5 0 R >> >> >>".to_owned(),
            format!("<< /Length {} >>\nstream\n{stream}\nendstream", stream.len()),
            "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>".to_owned(),
        ];
        let mut pdf = "%PDF-1.4\n".to_owned();
        let mut places = Vec::new();
        for (i, object) in objects.iter().enumerate() {
            places.push(pdf.len());
            pdf.push_str(&format!("{} 0 obj\n{object}\nendobj\n", i + 1));
        }
        let start = pdf.len();
        pdf.push_str("xref\n0 6\n0000000000 65535 f \n");
        for place in places {
            pdf.push_str(&format!("{place:010} 00000 n \n"));
        }
        pdf.push_str(&format!(
            "trailer << /Size 6 /Root 1 0 R >>\nstartxref\n{start}\n%%EOF"
        ));
        assert_eq!(text(&save("a.pdf", pdf.as_bytes())), "Hello from a PDF");
        assert!(
            read(&save("b.pdf", b"%PDF-1.4 broken"))
                .unwrap_err()
                .contains("damaged")
        );
    }

    #[test]
    fn urdu_in_pdfs_becomes_normal_text() {
        // This is what a PDF that was made by a browser contains.
        assert_eq!(turn_around("ﻦﺘﻣ 3.14 ﮟﯿﻣ  ودرا"), "اردو  میں 3.14 متن");
        assert_eq!(turn_around("Only English, 12."), "Only English, 12.");
        assert_eq!(turn_around("اردو"), "اردو", "this is normal already");
        assert_eq!(turn_around(""), "");
    }

    #[test]
    fn pictures_become_small() {
        let mut big = image::RgbaImage::new(3000, 1500);
        big.put_pixel(0, 0, image::Rgba([0, 0, 0, 255]));
        let mut png = Cursor::new(Vec::new());
        big.write_to(&mut png, image::ImageFormat::Png).unwrap();
        let contents = read(&save("a.PNG", png.get_ref())).unwrap();
        assert_eq!(
            (contents.kind, contents.extension()),
            (Kind::Picture, "jpg")
        );
        let small = image::load_from_memory(&contents.data).unwrap().into_rgb8();
        assert_eq!(small.dimensions(), (1344, 672));
        assert!(
            small.get_pixel(700, 300).0[0] > 250,
            "transparent becomes white"
        );
        assert!(read(&save("a.jpg", b"no")).is_err());
    }

    #[test]
    fn short_documents_are_read_completely() {
        let documents = [("a.txt".to_owned(), "Water boils at 100 degrees.".to_owned())];
        let reading = select("When?", &documents, 1000);
        assert!(reading.text.contains("name=\"a.txt\"") && reading.text.contains("100 degrees"));
        assert_eq!(reading.note, None);
        assert_eq!(select("x", &[], 10), Reading::default());
    }

    #[test]
    fn long_documents_give_the_parts_that_matter() {
        let filler = "The weather was calm and nothing happened that day. ".repeat(18);
        let mut parts = vec![filler; 60];
        parts[0].insert_str(0, "Report of the year. ");
        parts[41] = "The new bridges cost nine million euros and opened in May. ".repeat(10);
        let documents = [("report.pdf".to_owned(), parts.join("\n\n"))];
        let reading = select("How much did the bridge cost?", &documents, 900);
        assert!(reading.text.contains("nine million"));
        assert!(
            reading.text.contains("Report of the year"),
            "the beginning helps"
        );
        assert!(tokens(&reading.text) < 1000);
        assert!(reading.note.unwrap().contains("parts of your files"));

        // A question about everything gets parts from everywhere.
        let numbered: Vec<_> = (0..64)
            .map(|i| format!("Chapter {i}. {}", "blah ".repeat(150)))
            .collect();
        let documents = [("b.txt".to_owned(), numbered.join("\n\n"))];
        let text = select("zzz?", &documents, 1200).text;
        assert!(text.contains("Chapter 0.") && text.contains("Chapter 32."));
    }

    #[test]
    fn passages_never_break_characters() {
        let text = "سلام دنیا ".repeat(500);
        let passages = split(&text);
        assert!(passages.len() > 4 && passages.iter().all(|p| p.chars().count() <= PASSAGE));
        assert!(split("").is_empty());
    }
}
