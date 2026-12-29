use super::*;
use objc2::AnyThread;
use std::cell::Cell;

define_class!(
    #[unsafe(super = NSView)]
    #[thread_kind = MainThreadOnly]
    #[ivars = Cell<bool>]
    struct ForwardRow;
    impl ForwardRow {
        #[unsafe(method(mouseEntered:))]
        fn entered(&self, _: &NSEvent) {
            self.ivars().set(true);
            self.setNeedsDisplay(true);
        }
        #[unsafe(method(mouseExited:))]
        fn exited(&self, _: &NSEvent) {
            self.ivars().set(false);
            self.setNeedsDisplay(true);
        }
        #[unsafe(method(drawRect:))]
        fn draw(&self, _: NSRect) {
            if self.ivars().get() {
                tint(0xdbe9ff,0x33476a).colorWithAlphaComponent(0.54).setFill();
                NSBezierPath::bezierPathWithRoundedRect_xRadius_yRadius(self.bounds(),13.,13.).fill();
            }
        }
    }
);

impl ForwardRow {
    fn new_row(mtm: MainThreadMarker, frame: NSRect) -> Object<Self> {
        let row = Self::alloc(mtm).set_ivars(Cell::new(false));
        // The row implements both event selectors and owns its tracking area.
        unsafe {
            let row: Object<Self> = msg_send![super(row),initWithFrame:frame];
            let options = NSTrackingAreaOptions::MouseEnteredAndExited
                | NSTrackingAreaOptions::ActiveInKeyWindow
                | NSTrackingAreaOptions::InVisibleRect;
            let area = NSTrackingArea::initWithRect_options_owner_userInfo(
                NSTrackingArea::alloc(),
                NSRect::ZERO,
                options,
                Some(&row),
                None,
            );
            row.addTrackingArea(&area);
            row
        }
    }
}

pub(super) struct Forwards {
    pub scroll: Object<NSScrollView>,
    rows: Object<ProfileRows>,
    lines: RefCell<Vec<String>>,
    last_layout: Cell<Option<(NSSize, Lang)>>,
}

fn columns(line: &str) -> Option<(&str, &str, &str)> {
    let mut parts = line.splitn(3, '\t');
    let kind = match parts.next()? {
        "-L" => tr("本地", "Local"),
        "-R" => tr("远程", "Remote"),
        "-D" => "SOCKS",
        other => other,
    };
    let listen = parts.next()?;
    let target = parts.next().unwrap_or("").trim_start_matches("→ ");
    Some((kind, listen, target))
}

impl Forwards {
    pub fn new(parent: &NSView) -> Self {
        let mtm = parent.mtm();
        let scroll =
            NSScrollView::initWithFrame(NSScrollView::alloc(mtm), rect(0., 0., 600., 180.));
        scroll.setDrawsBackground(false);
        scroll.setHasVerticalScroller(true);
        scroll.setHasHorizontalScroller(true);
        scroll.setAutohidesScrollers(true);
        let rows: Object<ProfileRows> =
            unsafe { msg_send![ProfileRows::alloc(mtm),initWithFrame:NSRect::ZERO] };
        scroll.setDocumentView(Some(&rows));
        add(parent, &scroll);
        Self {
            scroll,
            rows,
            lines: RefCell::default(),
            last_layout: Cell::new(None),
        }
    }

    pub fn show(&self, d: &Delegate, lines: Vec<String>) {
        let changed = *self.lines.borrow() != lines;
        if changed {
            self.lines.replace(lines);
            self.last_layout.set(None);
        }
        self.layout(d);
        if changed {
            self.rows.scrollPoint(NSPoint::ZERO);
        }
    }

    pub fn layout(&self, d: &Delegate) {
        let size = self.scroll.contentSize();
        let key = Some((size, lang()));
        if self.last_layout.replace(key) == key {
            return;
        }
        let lines = self.lines.borrow();
        for old in self.rows.subviews().iter() {
            old.removeFromSuperview();
        }
        let compact = size.width < 560.;
        let font = NSFont::monospacedSystemFontOfSize_weight(if compact { 12. } else { 13.5 }, 0.);
        let attrs =
            NSDictionary::from_slices(&[unsafe { NSFontAttributeName }], &[&*font as &AnyObject]);
        let measure = |s: &str| unsafe { string(s).sizeWithAttributes(Some(&attrs)).width.ceil() };
        let mut listen_width: f64 = 0.;
        let mut destination_width: f64 = 126.;
        let mut has_columns = false;
        for line in lines.iter() {
            if let Some((_, listen, target)) = columns(line) {
                has_columns = true;
                listen_width = listen_width.max(measure(listen));
                destination_width = destination_width.max(measure(target) + 12.);
            }
        }
        let listen_x = if compact {
            78.
        } else {
            (size.width * 0.14).max(86.)
        };
        // Keep the copy action next to the address it copies, even when the
        // destination is wider than the window.
        let copy_x = listen_x + listen_width + 7.;
        let arrow_x = (copy_x + 38.).max(listen_x + size.width * 0.32);
        let destination_x = arrow_x
            + if compact {
                28.
            } else {
                (size.width * 0.085).min(69.)
            };
        let w = size.width.max(destination_x + destination_width + 13.);
        let row_h = if size.height < 165. { 40. } else { 54. };
        let mut y = if has_columns { 36. } else { 0. };
        self.rows
            .setFrameSize(NSSize::new(w, y + row_h * lines.len() as f64));
        if has_columns {
            for (x, name) in [
                (13., tr("类型", "Type")),
                (listen_x, tr("监听地址", "Listen address")),
                (destination_x, tr("目标地址", "Destination")),
            ] {
                text(&self.rows, name, rect(x, 9., 150., 20.), 12., false)
                    .setTextColor(Some(&secondary()));
            }
        }
        for (index, line) in lines.iter().enumerate() {
            let row = ForwardRow::new_row(d.mtm(), rect(0., y, w, row_h));
            add(&self.rows, &row);
            rule(&row, rect(0., row_h - 1., w, 0.65));
            let cell = |value: &str, x, width| {
                let field = text(
                    &row,
                    value,
                    rect(x, (row_h - 21.) / 2., width, 21.),
                    13.5,
                    false,
                );
                field.setFont(Some(&font));
                field.setSelectable(true);
                if measure(value) + 4. > width {
                    field.setToolTip(Some(&string(value)));
                    field.setLineBreakMode(NSLineBreakMode::ByTruncatingMiddle);
                }
                field.setTextColor(Some(&tint(0x344e72, 0xcbdcf7)));
            };
            if let Some((kind, listen, target)) = columns(line) {
                let badge_width = if lang() == Lang::Zh && kind != "SOCKS" {
                    44.
                } else if compact {
                    56.
                } else {
                    66.
                };
                rounded_fill(
                    &row,
                    rect(13., (row_h - 23.) / 2., badge_width, 23.),
                    8.,
                    &tint(0xe5edf9, 0x30405a).colorWithAlphaComponent(0.8),
                );
                let badge = text(
                    &row,
                    kind,
                    rect(13., (row_h - 18.) / 2., badge_width, 18.),
                    12.,
                    false,
                );
                badge.setAlignment(NSTextAlignment::Center);
                badge.setTextColor(Some(&secondary()));
                cell(listen, listen_x, listen_width + 6.);
                if !target.is_empty() {
                    glyph(
                        &row,
                        "arrow.right",
                        rect(arrow_x, (row_h - 17.) / 2., 17., 17.),
                        &accent(),
                    );
                    cell(target, destination_x, w - destination_x - 13.);
                }
                let copy = tool(
                    &row,
                    d,
                    sel!(copyForward:),
                    "doc.on.doc",
                    rect(copy_x, (row_h - 28.) / 2., 28., 28.),
                );
                copy.setImagePosition(NSCellImagePosition::ImageOnly);
                copy.setTag(index as isize);
                copy.setContentTintColor(Some(&accent()));
                hint(
                    &copy,
                    &format!("{} {listen}", tr("复制监听地址", "Copy listen address")),
                );
            } else {
                cell(line, 13., w - 23.);
            }
            y += row_h;
        }
    }

    pub fn copy(&self, button: &NSButton) {
        let lines = self.lines.borrow();
        let Some((_, address, _)) = lines.get(button.tag() as usize).and_then(|s| columns(s))
        else {
            return;
        };
        let board = NSPasteboard::generalPasteboard();
        board.clearContents();
        let copied = board.setString_forType(&string(address), unsafe { NSPasteboardTypeString });
        button.setImage(
            symbol(if copied {
                "checkmark"
            } else {
                "exclamationmark.triangle"
            })
            .as_deref(),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn confirmed_rules_keep_their_actual_listen_and_destination_addresses() {
        assert_eq!(
            columns("-R\t[::1]:55120\t→ [fd00::2]:443"),
            Some((tr("远程", "Remote"), "[::1]:55120", "[fd00::2]:443"))
        );
        assert_eq!(
            columns("-D\t127.0.0.1:1080"),
            Some(("SOCKS", "127.0.0.1:1080", ""))
        );
        assert_eq!(columns("SSH config  /tmp/path with spaces"), None);
        assert_eq!(
            columns("2 additional forwards (endpoints unavailable)"),
            None
        );
    }
}
