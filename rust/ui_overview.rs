use super::*;
use crate::runtime::traffic::Traffic;
use std::cell::Cell;
use std::collections::VecDeque;
use std::time::Instant;

const SAMPLES: usize = 48;

#[derive(Default)]
struct History {
    last: Option<Instant>,
    points: VecDeque<[Option<f64>; 3]>,
}

impl History {
    fn update(&mut self, at: Option<Instant>, sample: Option<Traffic>) -> bool {
        if self.last == at {
            return false;
        }
        self.last = at;
        let Some(s) = sample else {
            self.points.clear();
            return true;
        };
        if self.points.len() == SAMPLES {
            self.points.pop_front();
        }
        self.points
            .push_back([s.rtt_ms, s.rates.map(|r| r.0), s.rates.map(|r| r.1)]);
        true
    }
}

struct Plot {
    history: RefCell<History>,
    colors: [Object<NSColor>; 3],
}

define_class!(
    #[unsafe(super = NSView)]
    #[thread_kind = MainThreadOnly]
    #[ivars = Plot]
    struct Sparklines;
    impl Sparklines {
        #[unsafe(method(drawRect:))]
        fn draw(&self, _: NSRect) {
            let size = self.bounds().size;
            let data = self.ivars().history.borrow();
            for (i, color) in self.ivars().colors.iter().enumerate() {
                let (x, width) = column(size.width, i);
                draw_series(&data.points, i, color, x, width, size.height);
            }
        }
    }
);

fn draw_series(
    points: &VecDeque<[Option<f64>; 3]>,
    index: usize,
    color: &NSColor,
    x: f64,
    width: f64,
    height: f64,
) {
    let peak = points.iter().filter_map(|p| p[index]).fold(0.01, f64::max);
    let baseline = 3.;
    color.colorWithAlphaComponent(0.16).setFill();
    NSBezierPath::fillRect(rect(x, baseline, width, 1.));
    let Some(first) = points.iter().position(|p| p[index].is_some()) else {
        return;
    };
    let spacing = width / (points.len() - first).saturating_sub(1).max(1) as f64;
    let path = NSBezierPath::bezierPath();
    let mut last = None;
    for (j, point) in points.iter().enumerate() {
        let Some(sample) = point[index] else {
            last = None;
            continue;
        };
        let px = x + width - (points.len() - 1 - j) as f64 * spacing;
        let py = baseline + (height - 8.) * 0.83 * (sample / peak);
        let p = NSPoint::new(px, py);
        if let Some(previous) = last {
            let dx = spacing * 0.32;
            path.curveToPoint_controlPoint1_controlPoint2(
                p,
                NSPoint::new(px - spacing + dx, previous),
                NSPoint::new(px - dx, py),
            );
        } else {
            path.moveToPoint(p);
        }
        last = Some(py);
    }
    color.setStroke();
    path.setLineWidth(1.45);
    path.setLineJoinStyle(NSLineJoinStyle::Round);
    path.stroke();
    if let Some(y) = last {
        if points.iter().skip(first).all(|p| p[index].is_some()) {
            let start = x + width - (points.len() - 1 - first) as f64 * spacing;
            path.lineToPoint(NSPoint::new(x + width, baseline));
            path.lineToPoint(NSPoint::new(start, baseline));
            path.closePath();
            color.colorWithAlphaComponent(0.07).setFill();
            path.fill();
        }
        color.setFill();
        NSBezierPath::bezierPathWithOvalInRect(rect(x + width - 3.5, y - 1.75, 3.5, 3.5)).fill();
    }
}

fn column(width: f64, i: usize) -> (f64, f64) {
    let margin = (width * 0.038).min(29.);
    let span = (width + margin) / 3.;
    ((span * i as f64).round(), (span - margin).floor())
}

struct Metric {
    icon: Object<NSImageView>,
    label: Object<NSTextField>,
    value: Object<NSTextField>,
    detail: Object<NSTextField>,
    divider: Option<Object<NSBox>>,
}

pub(super) struct Metrics {
    pub panel: Object<NSView>,
    columns: [Metric; 3],
    plots: Object<Sparklines>,
    top: Object<NSBox>,
    bottom: Object<NSBox>,
    font_size: Cell<f64>,
    last_caption: Cell<Option<&'static str>>,
}

impl Metrics {
    pub fn new(parent: &NSView) -> Self {
        let mtm = parent.mtm();
        let panel = NSView::initWithFrame(NSView::alloc(mtm), NSRect::ZERO);
        add(parent, &panel);
        let colors = [
            tint(0x517fce, 0x88b9ff),
            tint(0x128e8e, 0x64e4d7),
            tint(0x897bca, 0xc8baff),
        ];
        let columns = std::array::from_fn(|i| {
            let icon = glyph(
                &panel,
                ["waveform.path.ecg", "arrow.down", "arrow.up"][i],
                NSRect::ZERO,
                &colors[i],
            );
            let label = text(&panel, "", NSRect::ZERO, 13., false);
            let value = text(&panel, "", NSRect::ZERO, 30., true);
            let detail = text(&panel, "", NSRect::ZERO, 12., false);
            detail.setTextColor(Some(&secondary()));
            let divider = (i > 0).then(|| rule(&panel, NSRect::ZERO));
            Metric {
                icon,
                label,
                value,
                detail,
                divider,
            }
        });
        let plots = Sparklines::alloc(mtm).set_ivars(Plot {
            history: RefCell::default(),
            colors,
        });
        let plots: Object<Sparklines> =
            unsafe { msg_send![super(plots),initWithFrame:NSRect::ZERO] };
        plots.setAccessibilityElement(false);
        add(&panel, &plots);
        let top = rule(&panel, NSRect::ZERO);
        let bottom = rule(&panel, NSRect::ZERO);
        Self {
            panel,
            columns,
            plots,
            top,
            bottom,
            font_size: Cell::new(30.),
            last_caption: Cell::new(None),
        }
    }

    pub fn layout(&self, frame: NSRect) {
        self.panel.setFrame(frame);
        self.last_caption.set(None);
        let (w, h) = (frame.size.width, frame.size.height);
        self.top.setFrame(rect(0., h - 1., w, 1.));
        self.bottom.setFrame(rect(0., 0., w, 1.));
        let pad = ((h - 100.) * 0.30).clamp(6., 22.);
        self.font_size
            .set((w / 21.).clamp(21., 30.).min((h - 92.).clamp(21., 30.)));
        for (i, c) in self.columns.iter().enumerate() {
            let (x, width) = column(w, i);
            let y = h - pad - 18.;
            c.icon.setFrame(rect(x, y, 16., 18.));
            c.label.setFrame(rect(x + 22., y, width - 20., 18.));
            c.value.setFrame(rect(x, y - 44., width, 40.));
            c.detail.setFrame(rect(x, y - 64., width, 18.));
            if let Some(divider) = &c.divider {
                divider.setFrame(rect(x - (w * 0.038).min(29.) / 2., pad, 1., h - 2. * pad));
            }
        }
        self.plots
            .setFrame(rect(0., pad, w, (h - 2. * pad - 89.).max(14.)));
        self.plots.setNeedsDisplay(true);
    }

    pub fn relocalize(&self) {
        for (c, name) in self.columns.iter().zip([
            tr("首跳延时", "First-hop latency"),
            tr("已接收", "Received"),
            tr("已发送", "Sent"),
        ]) {
            c.label.setStringValue(&string(name));
        }
        self.columns[0]
            .detail
            .setStringValue(&string(tr("TCP 往返时间", "TCP round trip")));
        self.panel.setToolTip(Some(&string(tr(
            "统计当前 SSH 传输连接的字节数，含协议开销。使用跳板时，延时测量到第一个 TCP 对端。",
            "Bytes on this SSH transport include protocol overhead. Latency measures the round trip to the first TCP peer.",
        ))));
    }

    pub fn clear_history(&self) {
        self.plots.ivars().history.borrow_mut().update(None, None);
        self.last_caption.set(None);
    }

    pub fn draw(&self, sample: Option<Traffic>, at: Option<Instant>, status: &'static str) {
        let changed = self.plots.ivars().history.borrow_mut().update(at, sample);
        if self.last_caption.replace(Some(status)) == Some(status) && !changed {
            return;
        }
        self.plots.setNeedsDisplay(true);
        let rtt = sample.and_then(|s| s.rtt_ms).map(|ms| {
            if ms < 1. {
                "< 1 ms".into()
            } else {
                format!("{ms:.0} ms")
            }
        });
        let values = [
            rtt,
            sample.map(|s| bytes(s.received as f64)),
            sample.map(|s| bytes(s.sent as f64)),
        ];
        for (c, value) in self.columns.iter().zip(values) {
            let s = value.as_deref().unwrap_or("–");
            let size = self
                .font_size
                .get()
                .min(c.value.frame().size.width * 1.88 / (s.len() as f64).max(1.));
            let attr = objc2_foundation::NSMutableAttributedString::from_nsstring(&string(s));
            let whole = NSRange::new(0, attr.length());
            let value_font = NSFont::monospacedDigitSystemFontOfSize_weight(size, 0.24);
            unsafe {
                attr.addAttribute_value_range(NSFontAttributeName, &value_font, whole);
                attr.addAttribute_value_range(NSForegroundColorAttributeName, &ink(), whole);
                if let Some((_, unit)) = s.rsplit_once(' ') {
                    attr.addAttribute_value_range(
                        NSFontAttributeName,
                        &NSFont::systemFontOfSize_weight(15., 0.12),
                        NSRange::new(whole.length - unit.len(), unit.len()),
                    );
                }
            }
            c.value.setAttributedStringValue(&attr);
            c.value.setToolTip(Some(&string(status)));
        }
        let rates = sample.and_then(|s| s.rates);
        for (c, rate) in self.columns[1..]
            .iter()
            .zip([rates.map(|r| r.0), rates.map(|r| r.1)])
        {
            c.detail.setStringValue(&string(
                &rate
                    .map(|r| format!("{}/s", bytes(r)))
                    .unwrap_or_else(|| status.to_string()),
            ));
        }
    }
}

fn bytes(mut amount: f64) -> String {
    let mut unit = "B";
    for next in ["KiB", "MiB", "GiB", "TiB", "PiB", "EiB"] {
        if amount < 1024. {
            break;
        }
        amount /= 1024.;
        unit = next;
    }
    if unit == "B" || amount >= 100. {
        format!("{amount:.0} {unit}")
    } else {
        format!("{amount:.1} {unit}")
    }
}

pub(super) fn more_menu(delegate: &Delegate, button: &NSButton) {
    let menu = NSMenu::new(delegate.mtm());
    for group in [
        &[
            (tr("SSH 命令…", "SSH Command…"), sel!(showCommand:)),
            (tr("会话记录…", "Session Log…"), sel!(showProfileLog:)),
        ][..],
        &[
            (tr("创建副本…", "Duplicate…"), sel!(duplicateProfile:)),
            (tr("导出…", "Export…"), sel!(exportSelected:)),
        ],
        &[(tr("移除…", "Remove…"), sel!(removeProfile:))],
    ] {
        if menu.numberOfItems() > 0 {
            menu.addItem(&NSMenuItem::separatorItem(delegate.mtm()));
        }
        for &(title, selector) in group {
            menu_item(&menu, title, Some(delegate), selector, "");
        }
    }
    menu.popUpMenuPositioningItem_atLocation_inView(None, NSPoint::new(0., 0.), Some(button));
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn trend_uses_fresh_samples_only_and_clears_between_sessions() {
        let mut history = History::default();
        let start = Instant::now();
        let sample = Traffic {
            rtt_ms: Some(23.5),
            sent: 8500,
            received: 9100,
            rates: None,
        };
        assert!(history.update(Some(start), Some(sample)));
        assert!(!history.update(Some(start), Some(sample)));
        assert_eq!(history.points[0], [Some(23.5), None, None]);
        for i in 1..=SAMPLES {
            let current = Traffic {
                rates: Some((i as f64, 0.)),
                ..sample
            };
            history.update(Some(start + Duration::from_secs(i as u64)), Some(current));
        }
        assert_eq!(history.points.len(), SAMPLES);
        assert_eq!(history.points[0], [Some(23.5), Some(1.), Some(0.)]);
        assert!(history.update(None, None));
        assert!(history.points.is_empty());
        assert!(!history.update(None, None));
    }
}
