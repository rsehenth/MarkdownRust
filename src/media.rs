//! Pictures the live preview shows in place of their source: local images, Mermaid and formulas.
use crate::net::{Net, is_remote};
use crate::theme::Palette;
use gpui::{App, AsyncApp, Hsla, Image, ImageFormat, RenderImage, SvgRenderer, WeakEntity};
use regex::{Captures, Regex};
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Component, Path, PathBuf, Prefix};
use std::rc::{Rc, Weak};
use std::sync::{Arc, LazyLock};
use std::time::{Duration, Instant};
use zorite_editor::EditorState;

pub const FORMULA_EM: f32 = 20.;
/// GPUI rasterizes SVG at twice its size (`SMOOTH_SVG_SCALE_FACTOR`).
const SVG_SCALE: f32 = 2.;
const MAX_IMAGE_BYTES: u64 = 50 * 1024 * 1024;

type Picture = Option<(Arc<RenderImage>, f32, f32)>;

/// Bitmaps kept by all documents together; above it the least recently shown ones are released.
const CACHE_BYTES: usize = 96 * 1024 * 1024;
/// A picture shown this recently is on the screen, or close to it.
const IN_USE: Duration = Duration::from_secs(5);

struct Entry {
    shown: Instant,
    /// `None` while a background task renders it.
    picture: Option<Picture>,
}

impl Entry {
    fn bytes(&self) -> usize {
        let image = self.picture.as_ref().and_then(Option::as_ref);
        image.map_or(0, |(image, ..)| image.as_bytes(0).map_or(0, <[u8]>::len))
    }
}

/// Renders each source once, outside the interface thread. A failure is kept too, so a broken
/// block is not tried again on every frame.
#[derive(Clone)]
struct Cache(Rc<Shelf>);

struct Shelf {
    entries: RefCell<HashMap<String, Entry>>,
    editor: WeakEntity<EditorState>,
    app: AsyncApp,
}

thread_local! {
    /// The caches of every open document. All live in the interface thread.
    static SHELVES: RefCell<Vec<Weak<Shelf>>> = const { RefCell::new(Vec::new()) };
}

/// The graphics memory of a bitmap is only freed when GPUI is told.
fn forget(images: Vec<Arc<RenderImage>>, cx: &mut App) {
    for image in images {
        cx.drop_image(image, None);
    }
}

impl Drop for Shelf {
    fn drop(&mut self) {
        let entries = self.entries.take().into_values();
        let images: Vec<_> = entries.filter_map(|e| Some(e.picture??.0)).collect();
        if !images.is_empty() {
            let task = self
                .app
                .spawn(async |cx| cx.update(|cx| forget(images, cx)));
            task.detach();
        }
    }
}

impl Cache {
    /// `None` while the picture is not ready; the editor shows the source and paints again later.
    fn get(&self, source: &str, render: impl FnOnce() -> Picture + Send + 'static) -> Picture {
        if let Some(entry) = self.0.entries.borrow_mut().get_mut(source) {
            entry.shown = Instant::now();
            return entry.picture.clone().flatten();
        }
        self.keep(source.to_owned(), None);
        let (cache, source) = (self.clone(), source.to_owned());
        let app = &self.0.app;
        let task = app.background_executor().spawn(async { render() });
        app.spawn(async move |cx| {
            cache.keep(source, Some(task.await));
            let released = release(CACHE_BYTES);
            cx.update(|cx| {
                forget(released, cx);
                let _ = cache.0.editor.update(cx, |_, cx| cx.notify());
            });
        })
        .detach();
        None
    }

    fn keep(&self, source: String, picture: Option<Picture>) {
        let shown = Instant::now();
        let entry = Entry { shown, picture };
        self.0.entries.borrow_mut().insert(source, entry);
    }
}

/// Takes the pictures shown longest ago, of any document, while all of them exceed the limit.
fn release(limit: usize) -> Vec<Arc<RenderImage>> {
    let shelves: Vec<Rc<Shelf>> = SHELVES.with_borrow_mut(|shelves| {
        shelves.retain(|shelf| shelf.strong_count() > 0);
        shelves.iter().filter_map(Weak::upgrade).collect()
    });
    let mut old = Vec::new();
    let mut bytes = 0;
    for (index, shelf) in shelves.iter().enumerate() {
        for (source, entry) in shelf.entries.borrow().iter().filter(|(_, e)| e.bytes() > 0) {
            bytes += entry.bytes();
            if entry.shown.elapsed() > IN_USE {
                old.push((entry.shown, index, source.clone()));
            }
        }
    }
    old.sort_unstable();
    let mut released = Vec::new();
    for (_, index, source) in old {
        if bytes <= limit {
            break;
        }
        if let Some(entry) = shelves[index].entries.borrow_mut().remove(&source) {
            bytes -= entry.bytes();
            released.extend(entry.picture.flatten().map(|(image, ..)| image));
        }
    }
    released
}

/// The format, from the first bytes: a name can lie, and a web address may have none.
pub fn format(bytes: &[u8]) -> Option<ImageFormat> {
    let start = String::from_utf8_lossy(&bytes[..bytes.len().min(4096)]);
    Some(match bytes {
        [0x89, b'P', b'N', b'G', ..] => ImageFormat::Png,
        [0xff, 0xd8, 0xff, ..] => ImageFormat::Jpeg,
        [b'G', b'I', b'F', b'8', ..] => ImageFormat::Gif,
        [b'R', b'I', b'F', b'F', _, _, _, _, b'W', b'E', b'B', b'P', ..] => ImageFormat::Webp,
        [b'B', b'M', ..] => ImageFormat::Bmp,
        _ if start.contains("<svg") => ImageFormat::Svg,
        _ => return None,
    })
}

/// An SVG can name other files, and the renderer opens them, even on another computer. Only what
/// is inside it stays.
fn closed(svg: &str) -> String {
    static LINK: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r#"(?i)(href\s*=\s*)("[^"]*"|'[^']*')"#).expect("a fixed, valid pattern")
    });
    let own = |found: &Captures| {
        let value = found[2][1..].trim_start().to_ascii_lowercase();
        match value.starts_with("data:") || value.starts_with('#') {
            true => found[0].to_owned(),
            false => format!("{}\"\"", &found[1]),
        }
    };
    LINK.replace_all(svg, own).into_owned()
}

fn from_svg(svg: &str, renderer: SvgRenderer) -> Picture {
    let image = Image::from_bytes(ImageFormat::Svg, closed(svg).into_bytes())
        .to_image_data(renderer)
        .ok()?;
    let size = image.size(0);
    let logical = |pixels: gpui::DevicePixels| i32::from(pixels) as f32 / SVG_SCALE;
    Some((image, logical(size.width), logical(size.height)))
}

pub fn mermaid(source: &str, renderer: SvgRenderer, dark: bool, net: &Net) -> Picture {
    let (kind, body) = crate::diagrams::dispatch(source);
    let svg = if kind == "mermaid" {
        merman::Renderer::new()
            .render_svg(body)
            .ok()?
            .svg()
            .to_owned()
    } else if kind == "plantuml" {
        net.plantuml(body)?
    } else {
        crate::diagrams::render_extra_svg(kind, body, dark)?
    };
    from_svg(&svg, renderer)
}

pub fn formula(latex: &str, color: Hsla) -> Picture {
    let formula = ratex_gpui::render::render_latex(latex, FORMULA_EM, 2., color)?;
    Some((formula.image, formula.width, formula.height))
}

/// The local file a Markdown image points to. Remote and network (UNC) sources are refused:
/// opening a document must not contact another computer.
pub fn local_image(folder: &Path, source: &str) -> Option<PathBuf> {
    let decoded = percent_decode(source)?;
    let plain = decoded.strip_prefix("file:///").unwrap_or(&decoded);
    if plain.contains("://") || plain.starts_with("data:") {
        return None;
    }
    let path = folder.join(plain);
    match path.components().next() {
        Some(Component::Prefix(prefix)) if matches!(prefix.kind(), Prefix::Disk(_)) => Some(path),
        _ => None,
    }
}

pub fn percent_decode(text: &str) -> Option<String> {
    let mut bytes = Vec::with_capacity(text.len());
    let mut rest = text.as_bytes();
    while let [first, tail @ ..] = rest {
        rest = tail;
        let hex = (*first == b'%')
            .then(|| {
                tail.get(..2)
                    .and_then(|pair| std::str::from_utf8(pair).ok())
            })
            .flatten()
            .and_then(|pair| u8::from_str_radix(pair, 16).ok());
        if hex.is_some() {
            rest = &tail[2..];
        }
        bytes.push(hex.unwrap_or(*first));
    }
    String::from_utf8(bytes).ok()
}

pub fn read(path: &Path) -> Option<Vec<u8>> {
    if std::fs::metadata(path).ok()?.len() > MAX_IMAGE_BYTES {
        return None;
    }
    std::fs::read(path).ok()
}

/// A picture of the document: a local file, or a web address when the person allowed them.
pub fn bytes(folder: &Path, source: &str, net: &Net) -> Option<Vec<u8>> {
    match is_remote(source) {
        true => net.image(source),
        false => read(&local_image(folder, source)?),
    }
}

pub fn image(
    folder: &Path,
    source: &str,
    renderer: SvgRenderer,
    net: &Net,
) -> Option<Arc<RenderImage>> {
    let bytes = bytes(folder, source, net)?;
    let format = format(&bytes)?;
    if format == ImageFormat::Svg {
        let bytes = closed(&String::from_utf8(bytes).ok()?).into_bytes();
        // The editor takes one bitmap pixel for one logical pixel.
        // shortcut: soft on high-density screens until the editor accepts a density (Stage 3).
        return renderer.render_single_frame(&bytes, 1. / SVG_SCALE).ok();
    }
    Image::from_bytes(format, bytes)
        .to_image_data(renderer)
        .ok()
}

/// `was` is what the pictures of this editor, in the same folder, were drawn with: those that would come out
/// the same stay as they are.
pub fn install(
    editor: &mut EditorState,
    folder: &Path,
    page: &'static Palette,
    net: Net,
    was: Option<(&'static Palette, Net)>,
    cx: &mut gpui::Context<EditorState>,
) {
    let (ink, dark) = (page.document("text"), page.dark);
    let same_net = was.as_ref().is_some_and(|(_, old)| *old == net);
    let old = was.map(|(page, _)| page);
    let cache = || {
        let shelf = Rc::new(Shelf {
            entries: RefCell::default(),
            editor: cx.weak_entity(),
            app: cx.to_async(),
        });
        SHELVES.with_borrow_mut(|shelves| shelves.push(Rc::downgrade(&shelf)));
        Cache(shelf)
    };
    if !same_net {
        let (images, svg, folder, net) = (cache(), cx.svg_renderer(), folder.to_owned(), net.clone());
        editor.set_block_image_provider(move |source| {
            let (folder, name, svg) = (folder.clone(), source.to_owned(), svg.clone());
            let net = net.clone();
            let picture = move || Some((image(&folder, &name, svg, &net)?, 0., 0.));
            images.get(source, picture).map(|(image, ..)| image)
        });
    }
    if !same_net || old.is_none_or(|old| old.dark != dark) {
        let (diagrams, renderer) = (cache(), cx.svg_renderer());
        editor.set_block_mermaid_provider(move |source| {
            let (text, renderer, net) = (source.to_owned(), renderer.clone(), net.clone());
            diagrams.get(source, move || mermaid(&text, renderer, dark, &net))
        });
    }
    if old.is_none_or(|old| old.document("text") != ink) {
        let formulas = cache();
        editor.set_block_math_em(FORMULA_EM);
        editor.set_block_math_provider(move |source| {
            let text = source.to_owned();
            formulas.get(source, move || formula(&text, ink))
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_files_on_a_local_drive_are_read() {
        let folder = Path::new(r"C:\notes");
        let found = |source| local_image(folder, source);
        assert_eq!(found("a%20b.png"), Some(folder.join("a b.png")));
        assert_eq!(
            found("file:///C:/x/a.png"),
            Some(PathBuf::from("C:/x/a.png"))
        );
        for source in [
            "https://example.com/a.png",
            r"\\server\share\a.png",
            "//server/share/a.png",
            "file://server/share/a.png",
            "%5C%5Cserver%5Cshare%5Ca.png",
            r"\\?\UNC\server\share\a.png",
            "data:image/png;base64,AA==",
        ] {
            assert_eq!(found(source), None, "{source}");
        }
    }

    #[test]
    fn a_picture_cannot_open_other_files() {
        let svg = r##"<svg><image xlink:href="//server/a.png"/><image href = '&#92;&#92;s\a'/><use href="#a"/><image href="data:image/png;base64,AA"/></svg>"##;
        let kept = r##"<svg><image xlink:href=""/><image href = ""/><use href="#a"/><image href="data:image/png;base64,AA"/></svg>"##;
        assert_eq!(closed(svg), kept);
        assert_eq!(format(svg.as_bytes()), Some(ImageFormat::Svg));
        assert_eq!(format(b"MZ"), None);
    }

    #[test]
    fn diagrams_and_formulas_render_or_fail_quietly() {
        let svg = merman::Renderer::new()
            .render_svg("flowchart LR\nA --> B")
            .unwrap();
        assert!(svg.svg().contains("<svg"));
        assert!(formula(r"\frac{a}{b}", gpui::black()).is_some());
        assert!(formula(r"\frac{a", gpui::black()).is_none());
    }
}
