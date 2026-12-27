//! The About window: what the program is, who is responsible for it and the way to its licenses.
use crate::chrome::icon_button;
use crate::i18n::{t, tf};
use crate::modals::Modal;
use crate::workspace::Workspace;
use gpui::{
    AnyElement, Context, FontWeight, Image, ImageFormat, IntoElement, ParentElement, SharedString,
    Styled, Window, div, img, px,
};
use gpui_component::button::{Button, ButtonVariants};
use gpui_component::{ActiveTheme, Sizable, h_flex, v_flex};
use std::sync::{Arc, LazyLock};

const OWNER: (&str, &str) = ("Lucas Sehnem", "https://github.com/rsehenth");
const REFERENCE: (&str, &str) = ("Markdown Core", "https://github.com/rsehenth/markdown-core");

pub fn logo() -> Arc<Image> {
    static LOGO: LazyLock<Arc<Image>> = LazyLock::new(|| {
        let icon = include_bytes!("../assets/icon.ico").to_vec();
        Arc::new(Image::from_bytes(ImageFormat::Ico, icon))
    });
    LOGO.clone()
}

impl Workspace {
    pub fn open_about(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let close = cx.focus_handle();
        close.focus(window, cx);
        self.modal = Some(Modal::About(close));
        cx.notify();
    }

    /// The licenses of the program and of everything in it, as a document.
    fn show_licenses(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.modal = None;
        let own = include_str!("../LICENSE");
        let others = include_str!("../THIRD_PARTY_NOTICES.md");
        self.new_tab(&format!("# Markdown Rust\n\n{own}\n\n{others}"), window, cx);
        self.run(&crate::commands::Run(crate::commands::Command::ToggleReading), window, cx);
    }

    pub fn render_about(&self, close: &gpui::FocusHandle, cx: &mut Context<Self>) -> AnyElement {
        let colors = cx.theme().colors;
        let link = |id: &'static str, (name, address): (&'static str, &'static str)| {
            Button::new(id)
                .link()
                .label(name)
                .tooltip(address)
                .accessibility_label(format!("{name}, {address}"))
                .on_click(move |_, _, cx| cx.open_url(address))
        };
        let row = |label: SharedString, value: AnyElement| {
            h_flex()
                .min_h(px(36.))
                .gap_4()
                .border_t_1()
                .border_color(colors.border)
                .child(div().flex_1().text_color(colors.muted_foreground).child(label))
                .child(value)
        };
        let version = [("version", env!("CARGO_PKG_VERSION"))];
        let licenses = Button::new("about-licenses")
            .link()
            .label(t("app.about.notices"))
            .on_click(cx.listener(|this, _, window, cx| this.show_licenses(window, cx)));
        v_flex()
            .child(
                h_flex()
                    .justify_between()
                    .pl_4()
                    .pr_2()
                    .h(px(44.))
                    .border_b_1()
                    .border_color(colors.border)
                    .text_sm()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(t("app.help.about"))
                    .child(
                        icon_button("about-x", "x", t("dialog.close"))
                            .on_click(cx.listener(|this, _, window, cx| this.close_modal(window, cx))),
                    ),
            )
            .child(
                h_flex()
                    .gap_4()
                    .p_5()
                    .child(img(logo()).size(px(72.)).flex_shrink_0())
                    .child(
                        v_flex()
                            .min_w_0()
                            .gap_1()
                            .child(div().text_xl().font_weight(FontWeight::BOLD).child("Markdown Rust"))
                            .child(
                                div()
                                    .text_sm()
                                    .text_color(colors.muted_foreground)
                                    .child(tf("app.about.version", &version)),
                            )
                            .child(div().text_sm().child(t("app.about.description"))),
                    ),
            )
            .child(
                v_flex()
                    .px_5()
                    .text_sm()
                    .child(row(t("app.about.owner"), link("about-owner", OWNER).into_any_element()))
                    .child(row(
                        t("app.about.reference"),
                        link("about-reference", REFERENCE).into_any_element(),
                    ))
                    .child(row(
                        t("app.about.license"),
                        div().child(t("app.about.licenseName")).into_any_element(),
                    )),
            )
            .child(
                h_flex()
                    .justify_between()
                    .gap_3()
                    .px_5()
                    .py_4()
                    .border_t_1()
                    .border_color(colors.border)
                    .child(licenses.small())
                    .child(
                        Button::new("about-close")
                            .primary()
                            .track_focus(close)
                            .label(t("dialog.close"))
                            .on_click(cx.listener(|this, _, window, cx| this.close_modal(window, cx))),
                    ),
            )
            .into_any_element()
    }
}
