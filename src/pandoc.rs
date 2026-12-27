//! Other formats, through a Pandoc the person installed. The program only starts it: nothing of
//! Pandoc comes with it.
use crate::export::{SYNTAX, Source};
use crate::{document, media, net};
use pulldown_cmark::{Event, Parser, Tag};
use std::ffi::{OsStr, OsString};
use std::io::Write;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// Set to the full path of `pandoc.exe` when it is not where its installer puts it.
const VARIABLE: &str = "MARKDOWN_RUST_PANDOC";
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub struct Format {
    pub name: &'static str,
    pub extension: &'static str,
    to: &'static str,
    /// Points to the pictures instead of holding them.
    linked: bool,
}

const fn format(name: &'static str, extension: &'static str, to: &'static str, linked: bool) -> Format {
    Format { name, extension, to, linked }
}

/// The formats of Markdown Core 1.3.0.
pub const FORMATS: [Format; 9] = [
    format("Word (.docx)", "docx", "docx", false),
    format("OpenDocument (.odt)", "odt", "odt", false),
    format("Rich Text Format (.rtf)", "rtf", "rtf", false),
    format("EPUB (.epub)", "epub", "epub3", false),
    format("LaTeX (.tex)", "tex", "latex", true),
    format("reStructuredText (.rst)", "rst", "rst", true),
    format("Org (.org)", "org", "org", true),
    format("MediaWiki (.wiki)", "wiki", "mediawiki", true),
    format("Textile (.textile)", "textile", "textile", true),
];

/// Files that Pandoc can bring in, by extension, and how it calls them.
const READABLE: [(&str, &str); 14] = [
    ("html", "html"),
    ("docx", "docx"),
    ("odt", "odt"),
    ("latex", "latex"),
    ("tex", "latex"),
    ("ltx", "latex"),
    ("rst", "rst"),
    ("rest", "rst"),
    ("org", "org"),
    ("wiki", "mediawiki"),
    ("dokuwiki", "dokuwiki"),
    ("textile", "textile"),
    ("opml", "opml"),
    ("epub", "epub"),
];

/// Only an `.exe`: Windows would run a script through its command line, where a name can be code.
pub fn find() -> Option<PathBuf> {
    let chosen = std::env::var_os(VARIABLE).map(PathBuf::from);
    let path = std::env::var_os("PATH").unwrap_or_default();
    let installed = ["ProgramFiles", "ProgramFiles(x86)", "LOCALAPPDATA"].map(std::env::var_os);
    let installed = installed.into_iter().flatten().map(|folder| Path::new(&folder).join("Pandoc"));
    let folders = std::env::split_paths(&path).chain(installed);
    let known = folders.map(|folder| folder.join("pandoc.exe"));
    chosen.into_iter().chain(known).find(|file| {
        file.is_absolute() && file.extension().is_some_and(|kind| kind.eq_ignore_ascii_case("exe")) && file.is_file()
    })
}

/// Runs Pandoc and returns what it wrote and its warnings.
fn run(arguments: &[OsString], input: &[u8], folder: &Path, online: bool) -> Result<(Vec<u8>, String), String> {
    let program = find().ok_or("Pandoc was not found")?;
    let mut command = Command::new(program);
    command.args(arguments).creation_flags(CREATE_NO_WINDOW);
    command.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
    if folder.is_dir() {
        command.current_dir(folder);
    }
    if !online {
        // Its own downloads fail at once: port 9 of this computer answers nothing.
        for name in ["http_proxy", "https_proxy", "HTTP_PROXY", "HTTPS_PROXY"] {
            command.env(name, "http://127.0.0.1:9");
        }
        command.env_remove("no_proxy").env_remove("NO_PROXY");
    }
    let mut child = command.spawn().map_err(|error| error.to_string())?;
    let (pipe, input) = (child.stdin.take(), input.to_vec());
    let feed = std::thread::spawn(move || pipe.map(|mut pipe| pipe.write_all(&input)));
    let done = child.wait_with_output().map_err(|error| error.to_string())?;
    let _ = feed.join();
    let notes = String::from_utf8_lossy(&done.stderr).trim().to_owned();
    match done.status.success() {
        true => Ok((done.stdout, notes)),
        false => Err(if notes.is_empty() { done.status.to_string() } else { notes }),
    }
}

/// The text without its front matter, and with a link in place of each picture that opening the
/// document would not load either: Pandoc would ask another computer for it.
fn prepared(source: &Source) -> String {
    let mut out = String::new();
    let mut done = 0;
    for (event, range) in Parser::new_ext(&source.text, SYNTAX).into_offset_iter() {
        if range.start < done {
            continue;
        }
        let new = match event {
            Event::Start(Tag::MetadataBlock(_)) => String::new(),
            Event::Start(Tag::Image { dest_url, .. }) => {
                let own = dest_url.starts_with("data:")
                    || media::local_image(&source.folder, &dest_url).is_some()
                    || (source.net.images && net::is_remote(&dest_url));
                if own {
                    continue;
                }
                // `![a](b)` without its first character is a link.
                source.text[range.clone()].trim_start_matches('!').to_owned()
            }
            Event::Html(html) | Event::InlineHtml(html) if html.to_lowercase().contains("<img") => {
                String::new()
            }
            _ => continue,
        };
        out += &source.text[done..range.start];
        out += &new;
        done = range.end;
    }
    out + &source.text[done..]
}

/// A folder for the pictures beside the file, never one that exists: it could be of the person.
fn pictures(to: &Path) -> PathBuf {
    let stem = to.file_stem().unwrap_or_default().to_string_lossy();
    let names = (1..).map(|n| if n == 1 { format!("{stem}_files") } else { format!("{stem}_files-{n}") });
    let mut free = names.map(|name| to.with_file_name(name)).filter(|folder| !folder.exists());
    free.next().unwrap_or_default()
}

/// Returns the warnings of Pandoc.
pub fn export(source: &Source, format: &Format, to: &Path) -> Result<String, String> {
    let known = run(&["--list-extensions=gfm".into()], b"", &source.folder, false)?.0;
    let known = String::from_utf8_lossy(&known).into_owned();
    let mut reader = String::from("gfm");
    for name in ["footnotes", "tex_math_dollars", "alerts", "superscript", "subscript"] {
        if known.lines().any(|line| line.trim().get(1..) == Some(name)) {
            reader += &format!("+{name}");
        }
    }
    let folder = to.parent().unwrap_or(&source.folder);
    let mut arguments: Vec<OsString> =
        ["-f", &reader, "-t", format.to, "-s", "-o", "-"].map(OsString::from).to_vec();
    arguments.push(format!("--metadata=lang:{}", source.language).into());
    if format.to == "epub3" {
        arguments.push(format!("--metadata=title:{}", source.name).into());
    }
    let option = |name: &str, value: &OsStr| {
        let mut option = OsString::from(name);
        option.push(value);
        option
    };
    arguments.push(option("--resource-path=", source.folder.as_os_str()));
    if format.linked && folder != source.folder {
        let pictures = pictures(to);
        arguments.push(option("--extract-media=", pictures.file_name().unwrap_or_default()));
    }
    let (bytes, notes) = run(&arguments, prepared(source).as_bytes(), folder, source.net.images)?;
    if bytes.is_empty() {
        return Err(notes);
    }
    document::write(to, &bytes).map_err(|error| error.to_string())?;
    Ok(notes)
}

/// Another format as Markdown. `None` for a file it does not read.
pub fn import(file: &Path) -> Option<Result<String, String>> {
    let extension = file.extension()?.to_string_lossy().to_lowercase();
    let (_, from) = READABLE.iter().find(|(own, _)| *own == extension)?;
    // In the sandbox the file cannot make Pandoc read others.
    let mut arguments: Vec<OsString> =
        ["-f", from, "-t", "gfm", "--wrap=none", "--sandbox"].map(OsString::from).to_vec();
    arguments.push(file.into());
    let done = run(&arguments, b"", file.parent()?, false);
    Some(done.map(|(text, _)| String::from_utf8_lossy(&text).replace("\r\n", "\n")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pictures_of_other_computers_become_links() {
        let mut source = Source {
            text: "---\na: 1\n---\n![l](a.png) ![r](https://e.com/a.png) x <img src=\"https://e.com/b.png\">\n\n\
                ![u](//server/share/a.png)\n"
                .into(),
            folder: "C:\\notes".into(),
            name: "x".into(),
            language: "en".into(),
            options: Default::default(),
            net: Default::default(),
        };
        let text = prepared(&source);
        assert_eq!(text.trim(), "![l](a.png) [r](https://e.com/a.png) x \n\n[u](//server/share/a.png)");
        source.net.images = true;
        assert!(prepared(&source).contains("![r](https"));
    }

    /// Pandoc is not part of the program: this runs where one is installed or named.
    #[test]
    fn every_format_is_written_and_read_back() {
        if find().is_none() {
            return eprintln!("not checked: no Pandoc here");
        }
        let folder = std::env::temp_dir().join(format!("markdown-rust-pandoc-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let source = Source {
            text: "# Title\n\nÁgua **b** $x^2$ ![p](fixtures/picture.svg)\n\n| a |\n|---|\n| 1 |\n".into(),
            folder: env!("CARGO_MANIFEST_DIR").into(),
            name: "x".into(),
            language: "en".into(),
            options: Default::default(),
            net: Default::default(),
        };
        for format in &FORMATS {
            let to = folder.join("out put").with_extension(format.extension);
            export(&source, format, &to).unwrap_or_else(|error| panic!("{}: {error}", format.name));
            assert!(std::fs::metadata(&to).unwrap().len() > 100, "{}", format.name);
            if let Some(text) = import(&to) {
                assert!(text.as_ref().unwrap().contains("Água **b**"), "{}: {text:?}", format.name);
            }
        }
        assert!(import(Path::new("C:\\x.exe")).is_none());
        std::fs::remove_dir_all(folder).unwrap();
    }
}
