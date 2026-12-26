//! Pictures the live preview shows in place of their source: local images, Mermaid and formulas.
use gpui::{App, Hsla, Image, ImageFormat, RenderImage, SvgRenderer};
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Component, Path, PathBuf, Prefix};
use std::rc::Rc;
use std::sync::Arc;

pub const FORMULA_EM: f32 = 20.;
/// GPUI rasterizes SVG at twice its size (`SMOOTH_SVG_SCALE_FACTOR`).
const SVG_SCALE: f32 = 2.;
const MAX_IMAGE_BYTES: u64 = 50 * 1024 * 1024;

type Picture = Option<(Arc<RenderImage>, f32, f32)>;

/// Renders each source once. `None` is cached too, so a broken block is not retried on every frame.
#[derive(Clone, Default)]
pub struct Cache(Rc<RefCell<HashMap<String, Picture>>>);

impl Cache {
    // shortcut: renders on the UI thread and never evicts; Stage 3 moves it to background tasks.
    pub fn get(&self, source: &str, render: impl FnOnce() -> Picture) -> Picture {
        if let Some(picture) = self.0.borrow().get(source) {
            return picture.clone();
        }
        let picture = render();
        self.0
            .borrow_mut()
            .insert(source.to_owned(), picture.clone());
        picture
    }
}

fn from_svg(svg: &str, renderer: SvgRenderer) -> Picture {
    let image = Image::from_bytes(ImageFormat::Svg, svg.as_bytes().to_vec())
        .to_image_data(renderer)
        .ok()?;
    let size = image.size(0);
    let logical = |pixels: gpui::DevicePixels| i32::from(pixels) as f32 / SVG_SCALE;
    Some((image, logical(size.width), logical(size.height)))
}

pub fn mermaid(source: &str, renderer: SvgRenderer) -> Picture {
    from_svg(
        merman::Renderer::new().render_svg(source).ok()?.svg(),
        renderer,
    )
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

fn percent_decode(text: &str) -> Option<String> {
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

pub fn image(folder: &Path, source: &str, renderer: SvgRenderer) -> Option<Arc<RenderImage>> {
    let path = local_image(folder, source)?;
    let format = match path.extension()?.to_str()?.to_lowercase().as_str() {
        "png" => ImageFormat::Png,
        "jpg" | "jpeg" => ImageFormat::Jpeg,
        "webp" => ImageFormat::Webp,
        "gif" => ImageFormat::Gif,
        "bmp" => ImageFormat::Bmp,
        "svg" => ImageFormat::Svg,
        _ => return None,
    };
    if std::fs::metadata(&path).ok()?.len() > MAX_IMAGE_BYTES {
        return None;
    }
    let bytes = std::fs::read(path).ok()?;
    if format == ImageFormat::Svg {
        // The editor takes one bitmap pixel for one logical pixel.
        // shortcut: soft on high-density screens until the editor accepts a density (Stage 3).
        return renderer.render_single_frame(&bytes, 1. / SVG_SCALE).ok();
    }
    Image::from_bytes(format, bytes)
        .to_image_data(renderer)
        .ok()
}

pub fn install(editor: &mut zorite_editor::EditorState, folder: &Path, ink: Hsla, cx: &mut App) {
    let renderer = cx.svg_renderer();
    let (images, folder, svg) = (Cache::default(), folder.to_owned(), renderer.clone());
    editor.set_block_image_provider(move |source| {
        let picture = || Some((image(&folder, source, svg.clone())?, 0., 0.));
        images.get(source, picture).map(|(image, ..)| image)
    });
    let diagrams = Cache::default();
    editor.set_block_mermaid_provider(move |source| {
        diagrams.get(source, || mermaid(source, renderer.clone()))
    });
    let formulas = Cache::default();
    editor.set_block_math_em(FORMULA_EM);
    editor.set_block_math_provider(move |source| formulas.get(source, || formula(source, ink)));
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
    fn diagrams_and_formulas_render_or_fail_quietly() {
        let svg = merman::Renderer::new()
            .render_svg("flowchart LR\nA --> B")
            .unwrap();
        assert!(svg.svg().contains("<svg"));
        assert!(formula(r"\frac{a}{b}", gpui::black()).is_some());
        assert!(formula(r"\frac{a", gpui::black()).is_none());
    }
}
