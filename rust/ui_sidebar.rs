use super::*;
use objc2::AnyThread;
use objc2_foundation::NSUserDefaults;
use std::collections::HashSet;

const WIDTH: f64 = 256.;
const ROW: f64 = 33.;

struct ConnectionIcon {
    outline: bool,
    active: bool,
}

define_class!(
    #[unsafe(super = NSButton)]
    #[thread_kind = MainThreadOnly]
    #[ivars = ConnectionIcon]
    struct ConnectionDot;

    impl ConnectionDot {
        #[unsafe(method(mouseEntered:))]
        fn entered(&self, _: &NSEvent) { self.update_icon(true); }

        #[unsafe(method(mouseExited:))]
        fn exited(&self, _: &NSEvent) { self.update_icon(false); }
    }
);

impl ConnectionDot {
    fn update_icon(&self, hovering: bool) {
        let icon = self.ivars();
        let name = match (hovering, icon.active, icon.outline) {
            (true, true, _) => "stop.fill",
            (true, false, _) => "play.fill",
            (false, _, true) => "circle",
            (false, _, false) => "circle.fill",
        };
        let size = if hovering { 12. } else { 8. };
        self.setSymbolConfiguration(Some(
            &NSImageSymbolConfiguration::configurationWithPointSize_weight(size, 0.2),
        ));
        self.setImage(symbol(name).as_deref());
    }

    fn add_to(row: &NSView, d: &Delegate, index: usize, name: &str, status: &str) {
        let active = running(status);
        let button = Self::alloc(d.mtm()).set_ivars(ConnectionIcon {
            outline: status == "Idle",
            active,
        });
        let frame = rect(row.bounds().size.width - 28., 0., 28., ROW);
        // The row owns the tracking area and its target button. Only the
        // trailing 28 points trigger a connection change.
        let button: Object<Self> = unsafe { msg_send![super(button), initWithFrame: frame] };
        button.setTag(index as isize);
        button.setBordered(false);
        button.setImagePosition(NSCellImagePosition::ImageOnly);
        button.setContentTintColor(Some(&status_color(status)));
        button.setAutoresizingMask(NSAutoresizingMaskOptions::ViewMinXMargin);
        button.update_icon(false);
        let label = if active {
            tr("断开", "Disconnect")
        } else {
            tr("连接", "Connect")
        };
        hint(&button, &format!("{label} {name}"));
        add(row, &button);
        unsafe {
            button.setTarget(Some(d));
            button.setAction(Some(sel!(toggleSidebar:)));
            let area = NSTrackingArea::initWithRect_options_owner_userInfo(
                NSTrackingArea::alloc(),
                NSRect::ZERO,
                NSTrackingAreaOptions::MouseEnteredAndExited
                    | NSTrackingAreaOptions::ActiveInKeyWindow
                    | NSTrackingAreaOptions::InVisibleRect,
                Some(&button),
                None,
            );
            row.addTrackingArea(&area);
        }
    }
}

#[derive(Clone, PartialEq, Eq, Hash, Debug)]
enum Group {
    Favorites,
    Tag(String),
    Untagged,
}

impl Group {
    fn name(&self) -> &str {
        match self {
            Group::Favorites => tr("收藏", "Favorites"),
            Group::Tag(tag) => tag,
            Group::Untagged => tr("隧道", "Tunnels"),
        }
    }
}

fn favorite_key(profile: &Profile) -> Object<NSString> {
    string(&format!("TunnelWingFavorite.{}", profile.id))
}

pub(super) fn favorite(profile: &Profile) -> bool {
    NSUserDefaults::standardUserDefaults().boolForKey(&favorite_key(profile))
}

pub(super) fn toggle_favorite(profile: &Profile) {
    NSUserDefaults::standardUserDefaults()
        .setBool_forKey(!favorite(profile), &favorite_key(profile));
}

fn group_for(p: &Profile, starred: bool) -> Group {
    if starred {
        Group::Favorites
    } else if let Some(name) = p.tags.iter().map(|s| s.trim()).find(|s| !s.is_empty()) {
        Group::Tag(name.into())
    } else {
        Group::Untagged
    }
}

fn groups(
    profiles: &[Profile],
    query: &str,
    is_favorite: impl Fn(&Profile) -> bool,
) -> Vec<(Group, Vec<usize>)> {
    let mut sections: Vec<(Group, Vec<usize>)> = vec![];
    for (index, p) in profiles
        .iter()
        .enumerate()
        .filter(|(_, p)| profile_matches(p, query))
    {
        let group = group_for(p, is_favorite(p));
        if let Some((_, rows)) = sections.iter_mut().find(|(g, _)| g == &group) {
            rows.push(index);
        } else if group == Group::Favorites {
            sections.insert(0, (group, vec![index]));
        } else {
            sections.push((group, vec![index]));
        }
    }
    sections
}

pub(super) struct Sidebar {
    count: Object<NSTextField>,
    count_dot: Object<NSBox>,
    pub query: Object<NSSearchField>,
    pub switch: Object<NSSwitch>,
    tint: Object<InactiveSwitchTint>,
    new_tunnel: Object<NSButton>,
    rows: Object<ProfileRows>,
    collapsed: RefCell<HashSet<Group>>,
    sections: RefCell<Vec<Group>>,
    items: RefCell<Vec<(usize, Object<NSView>)>>,
}

impl Sidebar {
    pub fn new(root: &NSView, d: &Delegate) -> Self {
        let mtm = d.mtm();
        let h = root.bounds().size.height;
        let panel = NSView::initWithFrame(NSView::alloc(mtm), rect(0., 0., WIDTH, h));
        let top = NSAutoresizingMaskOptions::ViewMinYMargin;
        let height = NSAutoresizingMaskOptions::ViewHeightSizable;
        panel.setAutoresizingMask(height);
        add(root, &panel);
        rounded_fill(&panel, panel.bounds(), 0., &tint(0xecf2fb, 0x192230))
            .setAutoresizingMask(height);
        rule(&panel, rect(WIDTH - 1., 0., 1., h)).setAutoresizingMask(height);
        let pad = rounded_fill(
            &panel,
            rect(211., h - 43., 28., 27.),
            9.,
            &tint(0xffffff, 0x293649),
        );
        pad.setAutoresizingMask(top);
        let new_tunnel = tool(&panel, d, sel!(newProfile:), "plus", pad.frame());
        new_tunnel.setImagePosition(NSCellImagePosition::ImageOnly);
        new_tunnel.setContentTintColor(Some(&accent()));
        let logo = rounded_fill(
            &panel,
            rect(17., h - 83., 30., 30.),
            10.,
            &tint(0xdde8ff, 0x314569),
        );
        logo.setAutoresizingMask(top);
        tinted_image(
            &panel,
            passage_mark(21.).as_deref(),
            rect(21.5, h - 78.5, 21., 21.),
            &tint(0x3268b7, 0xbdd7ff),
        )
        .setAutoresizingMask(top);
        text(
            &panel,
            "TunnelWing",
            rect(56., h - 83., 171., 27.),
            18.,
            true,
        )
        .setAutoresizingMask(top);
        let count_dot = rounded_fill(
            &panel,
            rect(23., h - 113., 7., 7.),
            3.5,
            &status_color("Idle"),
        );
        let count = text(&panel, "", rect(36., h - 120., 155., 21.), 13., false);
        count.setTextColor(Some(&secondary()));
        let switch = NSSwitch::initWithFrame(NSSwitch::alloc(mtm), rect(192., h - 122., 44., 25.));
        unsafe {
            switch.setTarget(Some(d));
            switch.setAction(Some(sel!(toggleAll:)));
        }
        switch.setControlSize(NSControlSize::Small);
        add(&panel, &switch);
        let size = switch.intrinsicContentSize();
        let center = switch.frame().mid();
        let track = rect(
            center.x - size.width / 2.,
            center.y - size.height / 2.,
            size.width,
            size.height,
        );
        let overlay: Object<InactiveSwitchTint> =
            unsafe { msg_send![InactiveSwitchTint::alloc(mtm),initWithFrame:track] };
        overlay.setAccessibilityElement(false);
        overlay.setHidden(true);
        add(&panel, &overlay);
        let query = search(
            &panel,
            d,
            "",
            sel!(filterProfiles:),
            rect(15., h - 166., 225., 32.),
        );
        let header: [&NSView; 6] = [&new_tunnel, &count, &count_dot, &switch, &overlay, &query];
        for field in header {
            field.setAutoresizingMask(top);
        }
        let scroll =
            NSScrollView::initWithFrame(NSScrollView::alloc(mtm), rect(10., 12., 236., h - 186.));
        scroll.setAutoresizingMask(height);
        scroll.setDrawsBackground(false);
        scroll.setHasVerticalScroller(true);
        scroll.setAutohidesScrollers(true);
        let frame = NSRect::new(NSPoint::ZERO, scroll.contentSize());
        let rows: Object<ProfileRows> =
            unsafe { msg_send![ProfileRows::alloc(mtm),initWithFrame:frame] };
        rows.setAutoresizingMask(NSAutoresizingMaskOptions::ViewWidthSizable);
        scroll.setDocumentView(Some(&rows));
        add(&panel, &scroll);
        Self {
            count,
            count_dot,
            query,
            switch,
            tint: overlay,
            new_tunnel,
            rows,
            collapsed: RefCell::default(),
            sections: RefCell::default(),
            items: RefCell::default(),
        }
    }

    pub fn relocalize(&self) {
        let query = string(tr("搜索隧道", "Find a tunnel"));
        self.query.setPlaceholderString(Some(&query));
        self.query.setAccessibilityLabel(Some(&query));
        self.switch
            .setAccessibilityLabel(Some(&string(tr("启用全部隧道", "Enable all tunnels"))));
        self.switch.setToolTip(Some(&string(tr(
          "有隧道正在连接、已连接或等待重连时开关保持开启。关闭会断开所有隧道，包括搜索隐藏的隧道。",
          "Stays on while any tunnel is connecting, connected, or retrying. Turn off to stop all tunnels, including hidden ones.",
        ))));
        hint(&self.new_tunnel, tr("新建隧道…", "New Tunnel…"));
    }

    pub fn update_tint(&self, key: bool) {
        self.tint.setHidden(!InactiveSwitchTint::should_show(
            key,
            self.switch.isEnabled(),
            self.switch.state(),
        ));
    }

    pub fn toggle_group(&self, index: usize) {
        if let Some(group) = self.sections.borrow().get(index) {
            let mut collapsed = self.collapsed.borrow_mut();
            if !collapsed.remove(group) {
                collapsed.insert(group.clone());
            }
        }
    }

    pub fn reveal(&self, index: usize) {
        if let Some((_, row)) = self.items.borrow().iter().find(|(i, _)| *i == index) {
            row.scrollRectToVisible(row.bounds());
        }
    }

    pub fn expand(&self, p: &Profile) {
        self.collapsed
            .borrow_mut()
            .remove(&group_for(p, favorite(p)));
    }

    pub fn draw(&self, d: &Delegate, state: &Workspace, statuses: &[String]) {
        let active = statuses
            .iter()
            .filter(|s| s.as_str() == "Connected")
            .count();
        let total = statuses.len();
        self.switch.setEnabled(total != 0);
        self.switch.setState(any_running(statuses) as isize);
        self.update_tint(self.switch.window().is_some_and(|w| w.isKeyWindow()));
        self.count.setStringValue(&string(&format!(
            "{active} / {total}  {}",
            tr("已连接", "connected")
        )));
        self.count_dot
            .setFillColor(&status_color(if active > 0 { "Connected" } else { "Idle" }));
        self.items.borrow_mut().clear();
        self.sections.borrow_mut().clear();
        for old in self.rows.subviews().iter() {
            old.removeFromSuperview();
        }
        let filter = self.query.stringValue().to_string().to_lowercase();
        let filter = filter.trim();
        let mut y = 0.;
        let w = self.rows.bounds().size.width - 10.;
        let groups = groups(&state.profiles, filter, favorite);
        let show_headers = filter.is_empty() && groups.len() > 1;
        for (group, indices) in groups {
            if show_headers {
                let closed = self.collapsed.borrow().contains(&group);
                let mut sections = self.sections.borrow_mut();
                let header = tool(
                    &self.rows,
                    d,
                    sel!(toggleGroup:),
                    if closed {
                        "chevron.right"
                    } else {
                        "chevron.down"
                    },
                    rect(10., y, w - 33., ROW),
                );
                header.setAlignment(NSTextAlignment::Left);
                header.setLineBreakMode(NSLineBreakMode::ByTruncatingTail);
                header.setFont(Some(&NSFont::systemFontOfSize_weight(12., 0.14)));
                header.setTitle(&string(group.name()));
                header.setTag(sections.len() as isize);
                let number = text(
                    &self.rows,
                    &indices.len().to_string(),
                    rect(w - 21., y + 8., 23., 17.),
                    11.,
                    false,
                );
                number.setTextColor(Some(&secondary()));
                number.setAlignment(NSTextAlignment::Right);
                sections.push(group);
                y += ROW;
                if closed {
                    continue;
                }
            }
            for index in indices {
                let profile = &state.profiles[index];
                let selected = state.selected == Some(index);
                let row = NSView::initWithFrame(NSView::alloc(d.mtm()), rect(5., y, w, ROW));
                row.setAutoresizingMask(NSAutoresizingMaskOptions::ViewWidthSizable);
                add(&self.rows, &row);
                if selected {
                    rounded_fill(&row, row.bounds(), 10., &tint(0xdbe8fe, 0x2b405e))
                        .setAutoresizingMask(NSAutoresizingMaskOptions::ViewWidthSizable);
                }
                let color = if selected { accent() } else { secondary() };
                let icon = if profile.config_file.is_some() {
                    "doc.text"
                } else {
                    match profile.forwards.first().map(|f| f.kind) {
                        Some(ForwardKind::Dynamic) => "globe",
                        Some(ForwardKind::Remote) => "arrow.up.right.square",
                        _ => "server.rack",
                    }
                };
                glyph(&row, icon, rect(11., 8., 16., 17.), &color);
                let title = text(
                    &row,
                    &profile.name,
                    rect(37., 6., w - 65., 20.),
                    13.5,
                    false,
                );
                title.setTextColor(Some(&color));
                title.setAutoresizingMask(NSAutoresizingMaskOptions::ViewWidthSizable);
                title.setAccessibilityElement(false);
                let status = &statuses[index];
                let button = action(
                    &row,
                    d,
                    &profile.name,
                    sel!(chooseProfile:),
                    rect(0., 0., w - 28., ROW),
                );
                button.setTransparent(true);
                button.setAutoresizingMask(NSAutoresizingMaskOptions::ViewWidthSizable);
                button.setTag(index as isize);
                button.setAccessibilitySelected(selected);
                hint(
                    &button,
                    &format!("{} · {}", profile.name, status_text(status)),
                );
                ConnectionDot::add_to(&row, d, index, &profile.name, status);
                self.items.borrow_mut().push((index, row));
                y += ROW;
            }
            if show_headers {
                y += 5.;
            }
        }
        if y == 0. {
            let empty = if filter.is_empty() {
                tr("尚无隧道", "No tunnels yet")
            } else {
                tr("无匹配的隧道", "No matching tunnels")
            };
            muted(&label(
                &self.rows,
                empty,
                rect(12., 8., 190., 25.),
                13.,
                false,
            ));
        }
        if let Some(scroll) = self.rows.enclosingScrollView() {
            self.rows
                .setFrameSize(NSSize::new(scroll.contentSize().width, y.max(ROW)));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grouping_keeps_original_indices_and_searches_every_tag() {
        let profiles = [
            Profile {
                name: "Alpha".into(),
                tags: vec!["prod".into(), "west".into()],
                ..Default::default()
            },
            Profile {
                name: "Beta".into(),
                tags: vec!["prod".into()],
                ..Default::default()
            },
            Profile {
                name: "Gamma".into(),
                tags: vec![" ".into(), "prod".into()],
                ..Default::default()
            },
            Profile {
                name: "Delta".into(),
                ..Default::default()
            },
        ];
        let starred = |p: &Profile| p.id == profiles[1].id;
        assert_eq!(
            groups(&profiles, "", starred),
            vec![
                (Group::Favorites, vec![1]),
                (Group::Tag("prod".into()), vec![0, 2]),
                (Group::Untagged, vec![3])
            ]
        );
        assert_eq!(
            groups(&profiles, "west", starred),
            vec![(Group::Tag("prod".into()), vec![0])]
        );
        assert!(groups(&profiles, "no-match", starred).is_empty());
        assert!(groups(&[], "", starred).is_empty());
    }
}
