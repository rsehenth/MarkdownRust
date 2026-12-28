//! Reads a window as a screen reader does: the tree of elements, the text by lines with its
//! style, the selection, and a selection asked through the interface.
use windows::Win32::Foundation::HWND;
use windows::Win32::System::Com::*;
use windows::Win32::UI::Accessibility::*;
use windows::core::Result;

pub fn quote(text: &str) -> String {
    let mut out = String::from("\"");
    for c in text.chars() {
        match c {
            '"' | '\\' => out.extend(['\\', c]),
            c if (c as u32) < 32 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out + "\""
}

struct Visit<'a> {
    walker: &'a IUIAutomationTreeWalker,
    nodes: Vec<String>,
    text: Option<IUIAutomationElement>,
    left: usize,
}

impl Visit<'_> {
    unsafe fn element(&mut self, element: &IUIAutomationElement, depth: usize) -> Result<()> {
        if self.left == 0 { return Ok(()) }
        self.left -= 1;
        let kind = element.CurrentLocalizedControlType()?.to_string();
        let name = element.CurrentName()?.to_string();
        let level = element.GetCurrentPropertyValue(UIA_LevelPropertyId).ok().and_then(|v| i32::try_from(&v).ok()).unwrap_or(0);
        self.nodes.push(format!("[{depth},{},{},{level}]", quote(&kind), quote(&name.chars().take(80).collect::<String>())));
        let is_text = element.GetCurrentPatternAs::<IUIAutomationTextPattern>(UIA_TextPatternId).is_ok();
        // Electron: the page is a document and the editor one of its groups; keep the innermost large one.
        if is_text && (self.text.is_none() || element.CurrentHasKeyboardFocus()?.as_bool()) {
            self.text = Some(element.clone());
        }
        let mut child = self.walker.GetFirstChildElement(element).ok();
        while let Some(current) = child {
            self.element(&current, depth + 1)?;
            child = self.walker.GetNextSiblingElement(&current).ok();
        }
        Ok(())
    }
}

/// The names in the list of files of a dialog of Windows.
pub fn files(window: isize) -> Result<Vec<String>> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let automation: IUIAutomation = CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER)?;
        let root = automation.ElementFromHandle(HWND(window as *mut _))?;
        let kind = |kind: UIA_CONTROLTYPE_ID| automation.CreatePropertyCondition(UIA_ControlTypePropertyId, &kind.0.into());
        let mut names = Vec::new();
        let lists = root.FindAll(TreeScope_Descendants, &kind(UIA_ListControlTypeId)?)?;
        for list in 0..lists.Length()? {
            let items = lists.GetElement(list)?.FindAll(TreeScope_Children, &kind(UIA_ListItemControlTypeId)?)?;
            for item in 0..items.Length()? { names.push(items.GetElement(item)?.CurrentName()?.to_string()) }
        }
        Ok(names)
    }
}

pub fn report(window: isize, limit: usize) -> Result<String> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let automation: IUIAutomation = CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER)?;
        let begin = std::time::Instant::now();
        let root = automation.ElementFromHandle(HWND(window as *mut _))?;
        let walker = automation.ControlViewWalker()?;
        let mut visit = Visit { walker: &walker, nodes: Vec::new(), text: None, left: limit };
        visit.element(&root, 0)?;
        let tree_ms = begin.elapsed().as_millis();
        let nodes = visit.nodes.join(",");
        let Some(element) = visit.text else {
            return Ok(format!("{{\"event\":\"uia\",\"treeMs\":{tree_ms},\"nodes\":[{nodes}],\"text\":null}}"));
        };
        let pattern: IUIAutomationTextPattern = element.GetCurrentPatternAs(UIA_TextPatternId)?;
        let begin = std::time::Instant::now();
        let document = pattern.DocumentRange()?;
        let length = document.GetText(-1)?.len();
        let text_ms = begin.elapsed().as_millis();
        // Line by line from the start, as "say all" does.
        let line = document.Clone()?;
        line.MoveEndpointByRange(TextPatternRangeEndpoint_End, &line, TextPatternRangeEndpoint_Start)?;
        line.ExpandToEnclosingUnit(TextUnit_Line)?;
        let begin = std::time::Instant::now();
        let mut lines = Vec::new();
        while lines.len() < limit {
            let text = line.GetText(400)?.to_string();
            let style = line.GetAttributeValue(UIA_StyleIdAttributeId).ok().and_then(|v| i32::try_from(&v).ok()).unwrap_or(0);
            let boxes = line.GetBoundingRectangles().ok().filter(|a| !a.is_null()).map_or(0, |a| (*a).rgsabound[0].cElements / 4);
            lines.push(format!("[{},{style},{boxes}]", quote(&text)));
            if line.Move(TextUnit_Line, 1)? == 0 { break }
        }
        let lines_ms = begin.elapsed().as_millis();
        let selection = |pattern: &IUIAutomationTextPattern| -> Result<String> {
            let ranges = pattern.GetSelection()?;
            if ranges.Length()? == 0 { return Ok("null".into()) }
            let range = ranges.GetElement(0)?;
            let before = document.Clone()?;
            before.MoveEndpointByRange(TextPatternRangeEndpoint_End, &range, TextPatternRangeEndpoint_Start)?;
            let line = range.Clone()?;
            line.ExpandToEnclosingUnit(TextUnit_Line)?;
            Ok(format!("{{\"at\":{},\"text\":{},\"line\":{}}}", before.GetText(-1)?.len(), quote(&range.GetText(400)?.to_string()), quote(&line.GetText(400)?.to_string())))
        };
        let caret = selection(&pattern)?;
        // Ask for the word "alvo" ("target") to be selected, as voice control or say-all does.
        let word = document.Clone()?;
        word.MoveEndpointByRange(TextPatternRangeEndpoint_End, &word, TextPatternRangeEndpoint_Start)?;
        word.ExpandToEnclosingUnit(TextUnit_Word)?;
        let mut asked = "null".to_owned();
        for _ in 0..2000 {
            if word.GetText(20)? .to_string().trim() == "alvo" {
                word.Select()?;
                std::thread::sleep(std::time::Duration::from_millis(400));
                asked = selection(&pattern)?;
                break;
            }
            if word.Move(TextUnit_Word, 1)? == 0 { break }
        }
        Ok(format!(
            "{{\"event\":\"uia\",\"treeMs\":{tree_ms},\"nodes\":[{nodes}],\"length\":{length},\"textMs\":{text_ms},\"linesMs\":{lines_ms},\"lines\":[{}],\"caret\":{caret},\"asked\":{asked}}}",
            lines.join(",")
        ))
    }
}
