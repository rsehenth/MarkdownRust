//! What the disk has against what the window has, line by line.
use crate::chrome::icon_button;
use crate::document::Document;
use crate::i18n::{t, tf};
use crate::modals::Modal;
use crate::workspace::Workspace;
use gpui::{
    AnyElement, Context, FontWeight, InteractiveElement, IntoElement, ParentElement, Role, StatefulInteractiveElement,
    SharedString, Styled, UniformListScrollHandle, Window, div, prelude::FluentBuilder, px,
    uniform_list,
};
use gpui_component::button::Button;
use gpui_component::scroll::ScrollableElement;
use gpui_component::{ActiveTheme, Sizable, h_flex, v_flex};
use similar::{Algorithm, ChangeTag, TextDiff};
use std::rc::Rc;
use std::time::Duration;

/// Lines kept around each change.
const AROUND: usize = 3;

#[derive(Debug, PartialEq)]
struct Line {
    tag: ChangeTag,
    /// The number of the line in the file and in the window.
    numbers: [Option<usize>; 2],
    text: SharedString,
    /// Lines without changes were left out before this one.
    gap: bool,
}

pub struct Comparison {
    name: String,
    lines: Rc<Vec<Line>>,
    scroll: UniformListScrollHandle,
}

fn compare(disk: &str, window: &str) -> Vec<Line> {
    // A pair of long texts with nothing in common would take minutes: then it answers with less detail.
    let diff = TextDiff::configure().algorithm(Algorithm::Myers).timeout(Duration::from_secs(3)).diff_lines(disk, window);
    let mut lines = Vec::new();
    for (index, group) in diff.grouped_ops(AROUND).iter().enumerate() {
        for (at, change) in group.iter().flat_map(|op| diff.iter_changes(op)).enumerate() {
            let text = change.value().trim_end_matches('\n');
            lines.push(Line {
                tag: change.tag(),
                numbers: [change.old_index(), change.new_index()].map(|line| line.map(|line| line + 1)),
                text: text[..text.floor_char_boundary(2000)].to_owned().into(),
                gap: index > 0 && at == 0,
            });
        }
    }
    lines
}

impl Workspace {
    pub fn open_comparison(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some((id, name, path)) = self.tab().and_then(|tab| Some((tab.id, tab.document.name(), tab.document.path.clone()?))) else {
            return;
        };
        let text = self.text(cx);
        cx.spawn_in(window, async move |this, cx| {
            let work = cx.background_executor().spawn(async move {
                let (_, disk) = Document::open(&path).ok()?;
                Some(compare(&disk, &text))
            });
            let lines = work.await;
            let _ = this.update_in(cx, |this, window, cx| {
                if this.tab().map(|tab| tab.id) != Some(id) || this.modal.is_some() {
                    return;
                }
                let Some(lines) = lines else {
                    return this.tell(tf("app.error.open", &[("name", &name)]), t("app.disk.unreadable"), window, cx);
                };
                this.modal = Some(Modal::Compare(Comparison { name, lines: Rc::new(lines), scroll: Default::default() }));
                this.focus.focus(window, cx);
                cx.notify();
            });
        })
        .detach();
    }

    pub fn render_comparison(&self, state: &Comparison, cx: &mut Context<Self>) -> AnyElement {
        let colors = cx.theme().colors;
        let lines = state.lines.clone();
        let count = |tag| lines.iter().filter(|line| line.tag == tag).count().to_string();
        let summary = tf("app.disk.summary", &[("removed", &count(ChangeTag::Delete)), ("added", &count(ChangeTag::Insert))]);
        let nothing = lines.is_empty();
        let list = uniform_list("comparison", lines.len(), move |range, _, _| {
            let row = |index: usize| {
                let line = &lines[index];
                let (mark, color, label) = match line.tag {
                    ChangeTag::Delete => ("−", Some(colors.danger), Some("app.disk.inFile")),
                    ChangeTag::Insert => ("+", Some(colors.success), Some("app.disk.inWindow")),
                    ChangeTag::Equal => ("", None, None),
                };
                let number = |line: Option<usize>| {
                    let text = line.map(|line| line.to_string()).unwrap_or_default();
                    div().w(px(44.)).flex_shrink_0().text_right().text_color(colors.muted_foreground).child(text)
                };
                let spoken = label.map_or(line.text.clone(), |label| format!("{}: {}", t(label), line.text).into());
                h_flex()
                    .id(("line", index))
                    .role(Role::ListItem)
                    .aria_label(spoken)
                    .h(px(22.))
                    .w_full()
                    .gap_2()
                    .pr_2()
                    .when(line.gap, |row| row.border_t_1().border_color(colors.border))
                    .when_some(color, |row, color| row.bg(color.opacity(0.14)))
                    .child(number(line.numbers[0]))
                    .child(number(line.numbers[1]))
                    .child(div().w_3().flex_shrink_0().when_some(color, |mark, color| mark.text_color(color)).child(mark))
                    .child(div().min_w_0().truncate().child(line.text.clone()))
            };
            range.map(row).collect::<Vec<_>>()
        });
        v_flex()
            .p_3()
            .gap_3()
            .child(
                h_flex()
                    .gap_2()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_sm()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(tf("app.disk.compareTitle", &[("name", &state.name)])),
                    )
                    .child(div().text_xs().text_color(colors.muted_foreground).child(summary))
                    .child(icon_button("compare-close", "x", t("dialog.close")).on_click(cx.listener(|this, _, window, cx| this.close_modal(window, cx)))),
            )
            .child(if nothing {
                div().py_4().text_sm().text_color(colors.muted_foreground).child(t("app.disk.equal")).into_any_element()
            } else {
                div()
                    .id("comparison-lines")
                    .role(Role::List)
                    .aria_label(t("app.disk.compare"))
                    .relative()
                    .h(px(440.))
                    .border_1()
                    .border_color(colors.border)
                    .rounded_md()
                    .font_family(crate::theme::CODE_FONT)
                    .text_xs()
                    .child(list.track_scroll(&state.scroll).size_full())
                    .vertical_scrollbar(&state.scroll)
                    .into_any_element()
            })
            .child(
                h_flex()
                    .justify_end()
                    .gap_2()
                    .child(Button::new("compare-reload").small().label(t("app.disk.reload")).on_click(cx.listener(|this, _, window, cx| {
                        this.close_modal(window, cx);
                        this.reload(window, cx);
                    })))
                    .child(Button::new("compare-keep").small().label(t("app.disk.keep")).on_click(cx.listener(|this, _, window, cx| {
                        this.close_modal(window, cx);
                        this.keep_mine(window, cx);
                    }))),
            )
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_lines_near_a_change_are_shown_with_their_numbers() {
        let text = |own: &str| (1..=40).map(|line| if line == 20 { format!("{own}\n") } else { format!("{line}\n") }).collect::<String>();
        let lines = compare(&text("disk"), &text("window"));
        assert_eq!(lines.len(), 8);
        let changed: Vec<_> = lines.iter().filter(|line| line.tag != ChangeTag::Equal).collect();
        assert_eq!((changed[0].numbers, changed[0].text.as_ref()), ([Some(20), None], "disk"));
        assert_eq!((changed[1].numbers, changed[1].text.as_ref()), ([None, Some(20)], "window"));
        assert!(compare("a\n", "a\n").is_empty());
    }
}
