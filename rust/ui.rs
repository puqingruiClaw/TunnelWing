use std::cell::{OnceCell, RefCell};

use objc2::rc::Retained;
use objc2::runtime::{AnyObject, ProtocolObject, Sel};
use objc2::{DefinedClass, MainThreadOnly, define_class, msg_send, sel};
use objc2_app_kit::*;
use objc2_foundation::{
    MainThreadMarker, NSArray, NSDictionary, NSNotification, NSObject, NSObjectProtocol, NSPoint,
    NSRange, NSRect, NSSize, NSString, NSTimer,
};

use crate::activity::Activity;
use crate::i18n::{self, Lang, lang, tr};
use crate::model::{self, Forward, ForwardKind, Profile, Store};
use crate::runtime::{Manager, ssh_address};

#[path = "ui_editor.rs"]
mod editor;
use editor::Editor;
#[path = "ui_activity.rs"]
mod activity_window;
use activity_window::LogWindow;
#[path = "ui_command.rs"]
mod command_window;
use command_window::CommandWindow;
#[path = "ui_forwards.rs"]
mod forwards;
#[path = "ui_horizon.rs"]
mod horizon;
#[path = "ui_sidebar.rs"]
mod sidebar;
#[path = "ui_style.rs"]
mod style;
use style::*;
#[path = "ui_overview.rs"]
mod overview;
#[path = "ui_transfer.rs"]
mod transfer;
use crate::runtime::traffic::Sampler;
use transfer::ImportSource;

type Object<T> = Retained<T>;

fn string(s: &str) -> Object<NSString> {
    NSString::from_str(s)
}

fn rect(x: f64, y: f64, w: f64, h: f64) -> NSRect {
    NSRect::new(NSPoint::new(x, y), NSSize::new(w, h))
}

fn add(parent: &NSView, child: &NSView) {
    parent.addSubview(child);
}

fn label(
    parent: &NSView,
    value: &str,
    frame: NSRect,
    size: f64,
    bold: bool,
) -> Object<NSTextField> {
    let field = NSTextField::wrappingLabelWithString(&string(value), parent.mtm());
    field.setFrame(frame);
    field.setFont(Some(&NSFont::systemFontOfSize_weight(
        size,
        if bold { 0.3 } else { 0.0 },
    )));
    add(parent, &field);
    field
}

fn muted(field: &NSTextField) {
    field.setTextColor(Some(&NSColor::secondaryLabelColor()));
}

fn action(
    parent: &NSView,
    target: &Delegate,
    title: &str,
    selector: Sel,
    frame: NSRect,
) -> Object<NSButton> {
    // The selector is an action implemented by Delegate and accepts a single sender.
    let button = unsafe {
        NSButton::buttonWithTitle_target_action(
            &string(title),
            Some(target),
            Some(selector),
            parent.mtm(),
        )
    };
    button.setFrame(frame);
    add(parent, &button);
    button
}

fn make_window(mtm: MainThreadMarker, title: &str, w: f64, h: f64) -> Object<NSWindow> {
    // Retained Rust owners manage the window lifetime, including after its close button is used.
    let window = unsafe {
        NSWindow::initWithContentRect_styleMask_backing_defer(
            NSWindow::alloc(mtm),
            rect(0., 0., w, h),
            NSWindowStyleMask::Titled
                | NSWindowStyleMask::Closable
                | NSWindowStyleMask::Miniaturizable,
            NSBackingStoreType::Buffered,
            false,
        )
    };
    unsafe { window.setReleasedWhenClosed(false) };
    window.setTitle(&string(title));
    window.center();
    window
}

fn menu_item(
    menu: &NSMenu,
    title: &str,
    target: Option<&AnyObject>,
    action: Sel,
    key: &str,
) -> Object<NSMenuItem> {
    let item = unsafe {
        menu.addItemWithTitle_action_keyEquivalent(&string(title), Some(action), &string(key))
    };
    if target.is_some() {
        unsafe { item.setTarget(target) };
    }
    item
}

fn group_menu(bar: &NSMenu, mtm: MainThreadMarker, title: &str) -> Object<NSMenu> {
    let item = NSMenuItem::new(mtm);
    let menu = NSMenu::initWithTitle(NSMenu::alloc(mtm), &string(title));
    item.setTitle(&string(title));
    item.setSubmenu(Some(&menu));
    bar.addItem(&item);
    menu
}

fn search(
    parent: &NSView,
    delegate: &Delegate,
    placeholder: &str,
    selector: Sel,
    frame: NSRect,
) -> Object<NSSearchField> {
    let field = NSSearchField::initWithFrame(NSSearchField::alloc(delegate.mtm()), frame);
    field.setPlaceholderString(Some(&string(placeholder)));
    field.setSendsSearchStringImmediately(true);
    unsafe {
        field.setTarget(Some(delegate));
        field.setAction(Some(selector));
    }
    add(parent, &field);
    field
}

fn application_menu(delegate: &Delegate, app: &NSApplication) {
    let mtm = delegate.mtm();
    let bar = NSMenu::new(mtm);
    let app_menu = group_menu(&bar, mtm, "TunnelWing");
    language_menu(&app_menu, delegate);
    let notifications = menu_item(
        &app_menu,
        tr("连接状态通知", "Connection Notifications"),
        Some(delegate),
        sel!(toggleNotifications:),
        "",
    );
    notifications.setState(
        delegate
            .ivars()
            .workspace
            .borrow()
            .activity
            .notifications_enabled() as isize,
    );
    app_menu.addItem(&NSMenuItem::separatorItem(mtm));
    menu_item(
        &app_menu,
        tr("退出 TunnelWing", "Quit TunnelWing"),
        None,
        sel!(terminate:),
        "q",
    );
    let file = group_menu(&bar, mtm, tr("文件", "File"));
    menu_item(
        &file,
        tr("新建隧道…", "New Tunnel…"),
        Some(delegate),
        sel!(newProfile:),
        "n",
    );
    menu_item(
        &file,
        tr("导入隧道…", "Import Tunnels…"),
        Some(delegate),
        sel!(importTunnels:),
        "",
    );
    menu_item(
        &file,
        tr("导出全部隧道…", "Export All Tunnels…"),
        Some(delegate),
        sel!(exportTunnels:),
        "",
    );
    menu_item(
        &file,
        tr("导入 SSH 配置…", "Import SSH Config…"),
        Some(delegate),
        sel!(importSsh:),
        "o",
    );
    menu_item(
        &file,
        tr(
            "导入 Swift 版 MyTunnel 数据库…",
            "Import MyTunnel Swift Database…",
        ),
        Some(delegate),
        sel!(importLegacy:),
        "",
    );
    menu_item(
        &file,
        tr("重新载入配置", "Reload Profiles"),
        Some(delegate),
        sel!(reload:),
        "r",
    );
    menu_item(
        &file,
        tr("关闭窗口", "Close Window"),
        None,
        sel!(performClose:),
        "w",
    );
    let edit = group_menu(&bar, mtm, tr("编辑", "Edit"));
    for (title, selector, key) in [
        (tr("撤销", "Undo"), sel!(undo:), "z"),
        (tr("剪切", "Cut"), sel!(cut:), "x"),
        (tr("复制", "Copy"), sel!(copy:), "c"),
        (tr("粘贴", "Paste"), sel!(paste:), "v"),
        (tr("全选", "Select All"), sel!(selectAll:), "a"),
    ] {
        menu_item(&edit, title, None, selector, key);
    }
    menu_item(
        &edit,
        tr("搜索隧道", "Find Tunnel"),
        Some(delegate),
        sel!(findTunnel:),
        "f",
    );
    let window = group_menu(&bar, mtm, tr("窗口", "Window"));
    menu_item(
        &window,
        tr("隧道管理", "Tunnels"),
        Some(delegate),
        sel!(showMain:),
        "0",
    );
    menu_item(
        &window,
        tr("会话记录…", "Session Log…"),
        Some(delegate),
        sel!(showLog:),
        "l",
    );
    app.setMainMenu(Some(&bar));
}

fn language_menu(menu: &NSMenu, delegate: &Delegate) {
    let languages = group_menu(menu, delegate.mtm(), "语言 / Language");
    for (language, title) in [(Lang::Zh, "简体中文"), (Lang::En, "English")] {
        let item = menu_item(&languages, title, Some(delegate), sel!(switchLanguage:), "");
        item.setTag(language as isize);
        item.setState((language == lang()) as isize);
    }
}

define_class!(
    #[unsafe(super = NSView)]
    #[thread_kind = MainThreadOnly]
    struct ProfileRows;
    impl ProfileRows {
        #[unsafe(method(isFlipped))]
        fn flipped(&self) -> bool { true }
    }
);

define_class!(
    #[unsafe(super = NSView)]
    #[thread_kind = MainThreadOnly]
    struct InactiveSwitchTint;

    impl InactiveSwitchTint {
        // All input, including clicks that activate the window, belongs to NSSwitch.
        #[unsafe(method_id(hitTest:))]
        fn hit_test(&self, _: NSPoint) -> Option<Object<NSView>> { None }

        #[unsafe(method(drawRect:))]
        fn draw(&self, _: NSRect) {
            let track = self.bounds();
            let height = track.size.height;
            let width = track.size.width;
            NSColor::controlAccentColor().setFill();
            NSBezierPath::bezierPathWithRoundedRect_xRadius_yRadius(track, height / 2., height / 2.).fill();

            let knob_height = height - 4.;
            let knob_width = (width - height + 2.).max(knob_height);
            let x = if self.userInterfaceLayoutDirection() == NSUserInterfaceLayoutDirection::RightToLeft {
                2.
            } else {
                width - knob_width - 2.
            };
            NSColor::whiteColor().setFill();
            NSBezierPath::bezierPathWithRoundedRect_xRadius_yRadius(
                rect(x, 2., knob_width, knob_height), knob_height / 2., knob_height / 2.,
            ).fill();
        }
    }
);

impl InactiveSwitchTint {
    fn should_show(key_window: bool, enabled: bool, state: NSControlStateValue) -> bool {
        !key_window && enabled && state == NSControlStateValueOn
    }
}

fn rounded_fill(parent: &NSView, frame: NSRect, radius: f64, color: &NSColor) -> Object<NSBox> {
    let shape = NSBox::initWithFrame(NSBox::alloc(parent.mtm()), frame);
    shape.setBoxType(NSBoxType::Custom);
    shape.setTitlePosition(NSTitlePosition::NoTitle);
    shape.setBorderWidth(0.);
    shape.setCornerRadius(radius);
    shape.setFillColor(color);
    shape.setAccessibilityElement(false);
    add(parent, &shape);
    shape
}

fn status_color(status: &str) -> Object<NSColor> {
    match status {
        "Connected" => NSColor::systemGreenColor(),
        "Reconnecting" => NSColor::systemRedColor(),
        failed if failed.starts_with("Failed:") => NSColor::systemRedColor(),
        _ => NSColor::systemGrayColor(),
    }
}

struct Chrome {
    window: Object<NSWindow>,
    sidebar: sidebar::Sidebar,
    detail: Object<NSView>,
    horizon: horizon::Horizon,
    metrics: overview::Metrics,
    title: Object<NSTextField>,
    favorite: Object<NSButton>,
    endpoint: Object<NSTextField>,
    state_fill: Object<NSBox>,
    state: Object<NSButton>,
    elapsed: Object<NSTextField>,
    rules_title: Object<NSTextField>,
    rules_count: Object<NSTextField>,
    rules: forwards::Forwards,
    notice: Object<NSTextField>,
    footer: Object<NSView>,
    edit_back: Object<NSBox>,
    more_back: Object<NSBox>,
    more: Object<NSButton>,
    primary: Object<NSButton>,
    edit: Object<NSButton>,
    status_item: Object<NSStatusItem>,
}

impl Chrome {
    fn new(d: &Delegate) -> Self {
        let mtm = d.mtm();
        let window = make_window(mtm, "TunnelWing", 1100., 706.);
        window.setStyleMask(
            window.styleMask()
                | NSWindowStyleMask::Resizable
                | NSWindowStyleMask::FullSizeContentView,
        );
        window.setTitlebarAppearsTransparent(true);
        window.setTitleVisibility(NSWindowTitleVisibility::Hidden);
        window.setContentMinSize(NSSize::new(760., 440.));
        window.setContentSize(NSSize::new(1100., 706.));
        window.setBackgroundColor(Some(&tint(0xffffff, 0x131824)));
        window.setMovableByWindowBackground(true);
        window.setDelegate(Some(ProtocolObject::from_ref(d)));
        window.center();
        let width = NSAutoresizingMaskOptions::ViewWidthSizable;
        let right = NSAutoresizingMaskOptions::ViewMinXMargin;
        let root = window.contentView().expect("window content view");
        let sidebar = sidebar::Sidebar::new(&root, d);
        let detail = NSView::initWithFrame(
            NSView::alloc(mtm),
            rect(
                256.,
                0.,
                root.bounds().size.width - 256.,
                root.bounds().size.height,
            ),
        );
        detail.setAutoresizingMask(width | NSAutoresizingMaskOptions::ViewHeightSizable);
        add(&root, &detail);
        let horizon = horizon::Horizon::new(&detail);
        let state_fill = rounded_fill(&detail, NSRect::ZERO, 12., &tint(0xe7f7f1, 0x183832));
        let state = action(&detail, d, "", sel!(showProfileLog:), NSRect::ZERO);
        state.setBordered(false);
        state.setImage(symbol("clock.arrow.circlepath").as_deref());
        state.setImagePosition(NSCellImagePosition::ImageLeading);
        state.setImageHugsTitle(true);
        state.setFont(Some(&NSFont::systemFontOfSize_weight(12., 0.27)));
        let elapsed = text(&detail, "", NSRect::ZERO, 12.5, false);
        elapsed.setFont(Some(&NSFont::monospacedDigitSystemFontOfSize_weight(
            12.5, 0.,
        )));
        elapsed.setTextColor(Some(&secondary()));
        let title = text(&detail, "", NSRect::ZERO, 32., true);
        let favorite = tool(&detail, d, sel!(toggleFavorite:), "star", NSRect::ZERO);
        favorite.setImagePosition(NSCellImagePosition::ImageOnly);
        favorite.setContentTintColor(Some(&tint(0x7297d0, 0x96b7ed)));
        let endpoint = text(&detail, "", NSRect::ZERO, 13.5, false);
        endpoint.setTextColor(Some(&secondary()));
        let metrics = overview::Metrics::new(&detail);
        let rules_title = text(&detail, "", NSRect::ZERO, 17., true);
        let rules_count = text(&detail, "", NSRect::ZERO, 12., true);
        rules_count.setTextColor(Some(&secondary()));
        let rules = forwards::Forwards::new(&detail);
        let notice = text(&detail, "", NSRect::ZERO, 12., false);
        notice.setTextColor(Some(&secondary()));
        let footer = NSView::initWithFrame(NSView::alloc(mtm), rect(39., 0., 766., 72.));
        add(&detail, &footer);
        rule(&footer, rect(0., 71., 766., 1.))
            .setAutoresizingMask(width | NSAutoresizingMaskOptions::ViewMinYMargin);
        let background = |frame, primary| {
            let color = if primary {
                tint(0xe5effe, 0x263b5b)
            } else {
                tint(0xffffff, 0x263044)
            };
            let shape = rounded_fill(&footer, frame, 11., &color.colorWithAlphaComponent(0.92));
            shape.setBorderColor(&tint(0x5279b8, 0xadccff).colorWithAlphaComponent(0.2));
            shape.setBorderWidth(0.8);
            shape.setAutoresizingMask(right);
            shape
        };
        let edit_back = background(rect(530., 19., 68., 34.), false);
        let more_back = background(rect(606., 19., 34., 34.), false);
        let primary_back = background(rect(652., 19., 114., 34.), true);
        let more = tool(&footer, d, sel!(showMore:), "ellipsis", more_back.frame());
        more.setImagePosition(NSCellImagePosition::ImageOnly);
        let edit = tool(&footer, d, sel!(editProfile:), "pencil", edit_back.frame());
        let primary = tool(&footer, d, sel!(primary:), "power", primary_back.frame());
        primary.setContentTintColor(Some(&accent()));
        for button in [&primary, &edit, &more] {
            button.setAutoresizingMask(right);
        }

        let status_item = NSStatusBar::systemStatusBar().statusItemWithLength(-1.);
        if let Some(button) = status_item.button(mtm) {
            if let Some(image) = passage_mark(19.) {
                button.setImage(Some(&image));
            } else {
                button.setTitle(&string("TunnelWing"));
            }
            button.setToolTip(Some(&string("TunnelWing")));
        }
        let chrome = Self {
            window,
            sidebar,
            detail,
            horizon,
            metrics,
            title,
            favorite,
            endpoint,
            state_fill,
            state,
            elapsed,
            rules_title,
            rules_count,
            rules,
            notice,
            footer,
            edit_back,
            more_back,
            more,
            primary,
            edit,
            status_item,
        };
        chrome.relocalize();
        chrome
    }

    fn relocalize(&self) {
        self.sidebar.relocalize();
        self.metrics.relocalize();
        hint(&self.more, tr("更多操作", "More actions"));
        self.edit.setTitle(&string(tr("编辑", "Edit")));
    }

    fn layout(&self) {
        let NSSize {
            width: w,
            height: h,
        } = self.detail.bounds().size;
        let pad = ((w - 500.) * 0.055 + 20.).clamp(20., 39.);
        let width = w - pad * 2.;
        let header = (h * 0.235).clamp(121., 165.);
        let chart = if self.metrics.panel.isHidden() {
            0.
        } else {
            (h * 0.25).clamp(114., 174.)
        };
        let top = h - header;
        let sy = h - (header * 0.19).max(26.) - 24.;
        let pill = self.state.intrinsicContentSize().width.ceil() + 30.;
        self.state_fill.setFrame(rect(pad, sy, pill, 24.));
        self.state.setFrame(rect(pad, sy, pill, 24.));
        self.elapsed
            .setFrame(rect(pad + pill + 12., sy + 2., 146., 20.));
        let title_size = (w / 23.).clamp(24., 32.);
        self.title
            .setFont(Some(&NSFont::systemFontOfSize_weight(title_size, 0.28)));
        let available = if self.elapsed.isHidden() {
            width - 32.
        } else {
            width * 0.56
        };
        let title_w = (self.title.intrinsicContentSize().width.ceil() + 7.).min(available);
        let baseline = sy - if h < 550. { 38. } else { 53. };
        self.title
            .setFrame(rect(pad - 2., baseline, title_w, title_size + 8.));
        self.favorite.setFrame(rect(
            pad + title_w + 4.,
            baseline + (title_size - 20.) / 2.,
            28.,
            28.,
        ));
        self.endpoint.setFrame(rect(
            pad,
            baseline - if h < 550. { 22. } else { 27. },
            if self.elapsed.isHidden() {
                width
            } else {
                width * 0.62
            },
            22.,
        ));
        self.horizon.layout();
        if chart > 0. {
            self.metrics.layout(rect(pad, top - chart, width, chart));
        }
        let section = top - chart - ((h - 410.) * 0.09).clamp(9., 29.) - 26.;
        let heading = self.rules_title.intrinsicContentSize().width.ceil() + 5.;
        self.rules_title.setFrame(rect(pad, section, heading, 25.));
        self.rules_count
            .setFrame(rect(pad + heading + 6., section + 2., 85., 19.));
        let footer = if h < 560. { 55. } else { 72. };
        self.footer
            .setFrame(rect(pad, (footer - 72.) / 2., width, 72.));
        let message = if self.notice.isHidden() { 0. } else { 25. };
        let floor = footer + message + 6.;
        self.notice.setFrame(rect(pad, footer + 5., width, 19.));
        self.rules.scroll.setFrame(rect(
            pad - 13.,
            floor,
            width + 26.,
            (section - floor - 8.).max(35.),
        ));
    }

    fn draw(&self, d: &Delegate, state: &Workspace, statuses: &[String]) {
        let enabled = any_running(statuses);
        self.sidebar.draw(d, state, statuses);
        let menu = NSMenu::new(d.mtm());
        menu_item(
            &menu,
            tr("打开 TunnelWing", "Open TunnelWing"),
            Some(d),
            sel!(showMain:),
            "",
        );
        menu.addItem(&NSMenuItem::separatorItem(d.mtm()));
        if enabled && statuses.iter().any(|s| !running(s)) {
            menu_item(
                &menu,
                tr("连接其余隧道", "Connect Remaining Tunnels"),
                Some(d),
                sel!(connectRemaining:),
                "",
            );
        }
        for (index, (profile, status)) in state.profiles.iter().zip(statuses).enumerate() {
            let title = format!(
                "{} {} · {}",
                if running(status) {
                    tr("断开", "Disconnect")
                } else {
                    tr("连接", "Connect")
                },
                profile.name,
                status_text(status)
            );
            let item = menu_item(&menu, &title, Some(d), sel!(toggleFromMenu:), "");
            item.setTag(index as isize);
        }
        if !state.profiles.is_empty() {
            menu.addItem(&NSMenuItem::separatorItem(d.mtm()));
        }
        menu_item(
            &menu,
            tr("新建隧道…", "New Tunnel…"),
            Some(d),
            sel!(newProfile:),
            "",
        );
        language_menu(&menu, d);
        menu_item(
            &menu,
            tr("退出 TunnelWing", "Quit TunnelWing"),
            None,
            sel!(terminate:),
            "",
        );
        self.status_item.setMenu(Some(&menu));

        let selected = state
            .selected
            .and_then(|idx| Some((state.profiles.get(idx)?, statuses.get(idx)?)));
        let details: [&NSView; 10] = [
            &self.edit_back,
            &self.more_back,
            &self.more,
            &self.edit,
            &self.rules_title,
            &self.rules_count,
            &self.state_fill,
            &self.state,
            &self.favorite,
            &self.rules.scroll,
        ];
        for view in details {
            view.setHidden(selected.is_none());
        }
        let confirmed = selected.is_some_and(|(_, s)| s == "Connected");
        self.metrics.panel.setHidden(!confirmed);
        self.elapsed.setHidden(!confirmed);
        self.state_fill.setFillColor(&*if confirmed {
            tint(0xe4f6ef, 0x183a32)
        } else {
            tint(0xeaf0fa, 0x253047)
        });
        let alert = selected.is_some_and(|(_, s)| s.starts_with("Failed:") || s == "Reconnecting");
        self.state.setContentTintColor(Some(&*if confirmed {
            tint(0x13785e, 0x75e7c6)
        } else if alert {
            tint(0xb63d4e, 0xff9ba0)
        } else {
            secondary()
        }));
        let mut notice = state.notice.text();
        let mut rows = vec![];
        match selected {
            Some((p, status)) => {
                self.title.setStringValue(&string(&p.name));
                let starred = sidebar::favorite(p);
                self.favorite
                    .setImage(symbol(if starred { "star.fill" } else { "star" }).as_deref());
                hint(
                    &self.favorite,
                    if starred {
                        tr("取消收藏", "Remove from Favorites")
                    } else {
                        tr("加入收藏", "Add to Favorites")
                    },
                );
                self.primary.setImage(symbol("power").as_deref());
                let connection = state.manager.active_profile(&p.id).unwrap_or(p);
                let mut endpoint = connection.host.clone();
                if !connection.user.is_empty() {
                    endpoint = format!("{}@{endpoint}", connection.user);
                }
                if let Some(port) = connection.port {
                    endpoint.push_str(&format!(" · {} {port}", tr("端口", "port")));
                }
                if !p.tags.is_empty() {
                    endpoint.push_str(&format!("   ·   {}", p.tags.join(" / ")));
                }
                self.endpoint.setStringValue(&string(&endpoint));
                let description = status_text(status);
                let caption = if status.starts_with("Failed: ") {
                    notice = description.clone();
                    tr("连接失败", "Connection failed")
                } else {
                    &description
                };
                self.state.setTitle(&string(caption));
                hint(
                    &self.state,
                    &format!("{description} · {}", tr("查看会话记录", "Show Session Log")),
                );
                self.title.setToolTip(Some(&string(&p.name)));
                self.endpoint.setToolTip(Some(&string(&endpoint)));
                self.primary.setTitle(&string(if running(status) {
                    tr("断开连接", "Disconnect")
                } else {
                    tr("连接", "Connect")
                }));

                self.rules_title.setStringValue(&string(if confirmed {
                    tr("已确认的转发", "Confirmed Forwards")
                } else if running(status) {
                    tr("等待确认的转发", "Pending Forwards")
                } else {
                    tr("已配置的转发", "Configured Forwards")
                }));
                rows = if confirmed {
                    state
                        .manager
                        .confirmed_forwards(&p.id)
                        .iter()
                        .map(|rule| rule.format(lang(), "\t"))
                        .collect()
                } else {
                    let mut lines: Vec<_> = connection.forwards.iter().map(forward_label).collect();
                    if let Some(file) = &connection.config_file {
                        lines.push(format!("{}  {file}", tr("SSH 配置文件", "SSH config")));
                    }
                    if lines.is_empty() {
                        lines.push(
                            tr(
                                "使用 SSH 主机配置中的转发规则",
                                "Use forwards from the SSH host configuration",
                            )
                            .into(),
                        );
                    }
                    lines
                };
                let count = rows.iter().filter(|s| s.contains('\t')).count();
                self.rules_count.setStringValue(&string(&if count <= 1 {
                    String::new()
                } else {
                    count.to_string()
                }));
            }
            None => {
                self.primary.setImage(symbol("plus").as_deref());
                self.title.setToolTip(None);
                self.endpoint.setToolTip(None);
                self.title
                    .setStringValue(&string(tr("创建第一条隧道", "Create your first tunnel")));
                self.endpoint.setStringValue(&string(tr(
                    "新建端口转发，或从已有 SSH 配置导入主机。",
                    "Create a port forward or import hosts from your SSH configuration.",
                )));
                self.state.setTitle(&string(""));
                self.primary
                    .setTitle(&string(tr("新建隧道…", "New Tunnel…")));
            }
        }
        self.notice.setHidden(notice.is_empty());
        self.notice.setStringValue(&string(&notice));
        self.notice.setToolTip(Some(&string(&notice)));
        self.layout();
        self.rules.show(d, rows);
    }
}

fn profile_matches(p: &Profile, filter: &str) -> bool {
    filter.is_empty()
        || std::iter::once(&p.name)
            .chain(std::iter::once(&p.host))
            .chain(p.tags.iter())
            .any(|value| value.to_lowercase().contains(filter))
}

fn unique_match(profiles: &[Profile], query: &str) -> Option<usize> {
    let query = query.trim();
    if query.is_empty() {
        return None;
    }
    let mut matches = profiles
        .iter()
        .enumerate()
        .filter(|(_, p)| profile_matches(p, query));
    let (index, _) = matches.next()?;
    matches.next().is_none().then_some(index)
}

fn forward_label(f: &Forward) -> String {
    let name = match f.kind {
        ForwardKind::Local => tr("本地", "Local"),
        ForwardKind::Remote => tr("远程", "Remote"),
        ForwardKind::Dynamic => "SOCKS",
    };
    let port = if f.port == 0 {
        tr("自动", "auto").into()
    } else {
        f.port.to_string()
    };
    let mut line = format!("{name}\t{}:{port}", ssh_address(&f.bind));
    if f.kind != ForwardKind::Dynamic {
        line.push_str(&format!("\t→ {}:{}", ssh_address(&f.target), f.target_port));
    }
    line
}

fn any_running(statuses: &[String]) -> bool {
    statuses.iter().any(|s| running(s))
}

fn running(status: &str) -> bool {
    ["Connecting", "Connected", "Reconnecting"]
        .iter()
        .any(|prefix| status.starts_with(prefix))
}

fn status_text(status: &str) -> String {
    if let Some(reason) = status.strip_prefix("Failed: ") {
        return format!(
            "{}{}",
            tr("连接失败：", "Connection failed: "),
            i18n::error_text(reason, lang())
        );
    }
    match status {
        "Idle" => tr("未连接", "Disconnected").into(),
        "Connecting" => tr("正在连接", "Connecting").into(),
        "Connected" => tr("已连接", "Connected").into(),
        "Reconnecting" => tr("等待重连", "Reconnecting").into(),
        _ => status.to_owned(),
    }
}

struct Workspace {
    activity: Activity,
    store: Store,
    profiles: Vec<Profile>,
    manager: Manager,
    selected: Option<usize>,
    statuses: Vec<String>,
    sampler: Sampler,
    notice: Notice,
}

#[derive(Default)]
enum Notice {
    #[default]
    None,
    Message(&'static str, &'static str),
    Imported(usize),
    Exported(usize),
    Error(String),
}

impl Notice {
    fn text(&self) -> String {
        match self {
            Self::None => String::new(),
            Self::Message(zh, en) => tr(zh, en).into(),
            Self::Imported(n) => match lang() {
                Lang::Zh => format!("已导入 {n} 条配置"),
                Lang::En if *n == 1 => "Imported 1 profile.".into(),
                Lang::En => format!("Imported {n} profiles."),
            },
            Self::Error(error) => i18n::error_text(error, lang()),
            Self::Exported(n) => match lang() {
                Lang::Zh => format!("已导出 {n} 条隧道。"),
                Lang::En if *n == 1 => "Exported 1 tunnel.".into(),
                Lang::En => format!("Exported {n} tunnels."),
            },
        }
    }
}

struct Ivars {
    workspace: RefCell<Workspace>,
    chrome: OnceCell<Chrome>,
    editor: RefCell<Option<Editor>>,
    log: OnceCell<LogWindow>,
    command: OnceCell<CommandWindow>,
}

define_class!(
    #[unsafe(super = NSObject)]
    #[thread_kind = MainThreadOnly]
    #[ivars = Ivars]
    struct Delegate;
    unsafe impl NSObjectProtocol for Delegate {}
    unsafe impl NSWindowDelegate for Delegate {
        #[unsafe(method(windowDidResize:))]
        fn window_did_resize(&self, _: &NSNotification) {
            if let Some(chrome) = self.ivars().chrome.get() {
                chrome.layout();
                chrome.rules.layout(self);
            }
        }

        #[unsafe(method(windowDidChangeOcclusionState:))]
        fn window_visibility_changed(&self, _: &NSNotification) {
            if let Some(chrome) = self.ivars().chrome.get() {
                chrome.horizon.visibility_changed(&chrome.window);
            }
        }
        #[unsafe(method(windowDidBecomeKey:))]
        fn window_did_become_key(&self, _: &NSNotification) {
            if let Some(chrome) = self.ivars().chrome.get() { chrome.sidebar.update_tint(true); }
        }
        #[unsafe(method(windowDidResignKey:))]
        fn window_did_resign_key(&self, _: &NSNotification) {
            if let Some(chrome) = self.ivars().chrome.get() { chrome.sidebar.update_tint(false); }
        }
    }
    unsafe impl NSMenuItemValidation for Delegate {
        #[unsafe(method(validateMenuItem:))]
        fn validate_menu_item(&self, item: &NSMenuItem) -> bool {
            item.action() != Some(sel!(exportTunnels:)) || !self.ivars().workspace.borrow().profiles.is_empty()
        }
    }
    unsafe impl NSApplicationDelegate for Delegate {
        #[unsafe(method(applicationDidFinishLaunching:))]
        fn launched(&self, _: &NSNotification) {
            let app = NSApplication::sharedApplication(self.mtm());
            application_menu(self, &app);
            let _ = self.ivars().chrome.set(Chrome::new(self));
            {
                let mut state = self.ivars().workspace.borrow_mut();
                let connect_all = std::env::args_os().nth(1).is_some_and(|arg| arg == "--connect-all-once");
                for profile in state.profiles.clone().into_iter().filter(|p| p.auto_start || connect_all) {
                    if let Err(err) = state.manager.start(&profile) { state.notice = Notice::Error(err); }
                }
            }
            self.refresh(true);
            self.show();
            if let Some(chrome) = self.ivars().chrome.get() {
                chrome.window.makeFirstResponder(None);
            }
            // The run loop retains the timer. Its selector below accepts the timer parameter.
            unsafe { NSTimer::scheduledTimerWithTimeInterval_target_selector_userInfo_repeats(
                0.35, self, sel!(onTick:), None, true) };
        }
        #[unsafe(method(applicationWillTerminate:))]
        fn terminating(&self, _: &NSNotification) {
            self.ivars().workspace.borrow_mut().manager.stop_all();
        }
        #[unsafe(method(applicationShouldHandleReopen:hasVisibleWindows:))]
        fn reopen(&self, _: &NSApplication, _: bool) -> bool {
            self.show();
            true
        }
    }
    impl Delegate {
        #[unsafe(method(switchLanguage:))]
        fn switch_language(&self, item: &NSMenuItem) {
            let next = match item.tag() { 0 => Lang::Zh, 1 => Lang::En, _ => return };
            let result = i18n::select(next, self.ivars().workspace.borrow().store.directory());
            if let Err(error) = result {
                self.notice(Notice::Error(format!("Save language preference: {error}")));
                return;
            }
            application_menu(self, &NSApplication::sharedApplication(self.mtm()));
            if let Some(chrome) = self.ivars().chrome.get() { chrome.relocalize(); }
            if let Some(editor) = self.ivars().editor.borrow().as_ref() { editor.relocalize(); }
            if let Some(panel) = self.ivars().command.get() { panel.relocalize(); }
            if let Some(log) = self.ivars().log.get() { log.relocalize(); }
            self.refresh(true);
        }
        #[unsafe(method(toggleFavorite:))]
        fn toggle_favorite(&self, _: &NSButton) {
            {
                let state = self.ivars().workspace.borrow();
                if let Some(p) = state.selected.and_then(|i| state.profiles.get(i)) {
                    sidebar::toggle_favorite(p);
                }
            }
            self.reveal_selection();
        }
        #[unsafe(method(toggleGroup:))]
        fn toggle_group(&self, button: &NSButton) {
            if let Some(chrome) = self.ivars().chrome.get() {
                chrome.sidebar.toggle_group(button.tag() as usize);
                self.refresh(true);
            }
        }
        #[unsafe(method(toggleSidebar:))]
        fn toggle_sidebar(&self, button: &NSButton) {
            if let Ok(index) = usize::try_from(button.tag()) { self.toggle(index); }
        }
        #[unsafe(method(copyForward:))]
        fn copy_forward(&self, button: &NSButton) {
            if let Some(chrome) = self.ivars().chrome.get() { chrome.rules.copy(button); }
        }
        #[unsafe(method(findTunnel:))]
        fn find_tunnel(&self, _: &AnyObject) {
            self.show();
            if let Some(chrome) = self.ivars().chrome.get() {
                chrome.window.makeFirstResponder(Some(&chrome.sidebar.query));
                // selectText: accepts nil for a programmatic action.
                unsafe { chrome.sidebar.query.selectText(None) };
            }
        }
        #[unsafe(method(filterProfiles:))]
        fn filter_profiles(&self, field: &NSSearchField) {
            let query = field.stringValue().to_string().to_lowercase();
            if query.trim().is_empty() && self.ivars().workspace.borrow().selected.is_some() {
                self.reveal_selection();
                return;
            }
            {
                let mut state = self.ivars().workspace.borrow_mut();
                if let Some(index) = unique_match(&state.profiles, &query)
                    && state.selected != Some(index)
                {
                    state.selected = Some(index);
                    state.notice = Notice::None;
                }
            }
            self.refresh(true);
        }
        #[unsafe(method(showLog:))]
        fn show_log(&self, _: &AnyObject) {
            self.open_log(None);
        }
        #[unsafe(method(showProfileLog:))]
        fn show_profile_log(&self, _: &AnyObject) {
            let state = self.ivars().workspace.borrow();
            if let Some(p) = state.selected.and_then(|i| state.profiles.get(i)) {
                let name = state.manager.active_profile(&p.id).unwrap_or(p).name.clone();
                self.open_log(Some(&name));
            }
        }
        #[unsafe(method(showCommand:))]
        fn show_command(&self, _: &AnyObject) {
            let panel = self.ivars().command.get_or_init(|| CommandWindow::new(self));
            panel.render(&self.ivars().workspace.borrow());
            panel.reset_copy_title();
            panel.window.makeKeyAndOrderFront(None);
        }
        #[unsafe(method(copyCommand:))]
        fn copy_command(&self, _: &AnyObject) {
            if let Some(panel) = self.ivars().command.get() {
                panel.copy_to(&NSPasteboard::generalPasteboard());
            }
        }
        #[unsafe(method(filterLog:))]
        fn filter_log(&self, _: &NSSearchField) {
            if let Some(log) = self.ivars().log.get() {
                log.render(&self.ivars().workspace.borrow().activity);
            }
        }
        #[unsafe(method(toggleNotifications:))]
        fn toggle_notifications(&self, item: &NSMenuItem) {
            let mut state = self.ivars().workspace.borrow_mut();
            let enable = !state.activity.notifications_enabled();
            match state.activity.set_notifications(enable) {
                Ok(()) => {
                    item.setState(enable as isize);
                    state.notice = if enable {
                        Notice::Message("已开启连接状态通知，请在系统提示中允许通知。", "Connection notifications enabled. Allow notifications when macOS asks.")
                    } else {
                        Notice::Message("已关闭连接状态通知。", "Connection notifications disabled.")
                    };
                }
                Err(e) => state.notice = Notice::Error(e),
            }
            drop(state);
            application_menu(self, &NSApplication::sharedApplication(self.mtm()));
            self.refresh(true);
        }
        #[unsafe(method(onTick:))]
        fn tick(&self, _: &NSTimer) {
            self.ivars().workspace.borrow_mut().manager.tick();
            self.refresh(false);
        }
        #[unsafe(method(showMain:))]
        fn show_main(&self, _: &AnyObject) { self.show(); }
        #[unsafe(method(chooseProfile:))]
        fn choose_profile(&self, sender: &NSButton) {
            let mut state = self.ivars().workspace.borrow_mut();
            state.selected = usize::try_from(sender.tag()).ok();
            state.notice = Notice::None;
            drop(state);
            self.refresh(true);
        }
        #[unsafe(method(primary:))]
        fn primary(&self, _: &AnyObject) {
            let idx = self.ivars().workspace.borrow().selected;
            if let Some(idx) = idx { self.toggle(idx); } else { self.edit(None); }
        }
        #[unsafe(method(showMore:))]
        fn show_more(&self, button: &NSButton) { overview::more_menu(self, button); }

        #[unsafe(method(toggleAll:))]
        fn toggle_all(&self, switch: &NSSwitch) {
            self.set_all_running(switch.state() == NSControlStateValueOn);
        }
        #[unsafe(method(connectRemaining:))]
        fn connect_remaining(&self, _: &NSMenuItem) {
            self.set_all_running(true);
        }
        #[unsafe(method(toggleFromMenu:))]
        fn toggle_from_menu(&self, item: &NSMenuItem) {
            if let Ok(idx) = usize::try_from(item.tag()) { self.toggle(idx); }
        }
        #[unsafe(method(newProfile:))]
        fn new_profile(&self, _: &AnyObject) { self.edit(None); }
        #[unsafe(method(editProfile:))]
        fn edit_profile(&self, _: &AnyObject) {
            let idx = self.ivars().workspace.borrow().selected;
            if let Some(idx) = idx { self.edit(Some(idx)); }
        }
        #[unsafe(method(duplicateProfile:))]
        fn duplicate_profile(&self, _: &AnyObject) {
            let state = self.ivars().workspace.borrow();
            let source = state.selected.and_then(|i| state.profiles.get(i)).cloned();
            drop(state);
            if let Some(source) = source { self.open_editor(|| Editor::duplicate(self, source)); }
        }
        #[unsafe(method(cancelEditor:))]
        fn cancel_editor(&self, _: &AnyObject) {
            if let Some(editor) = self.ivars().editor.borrow_mut().take() { editor.window.orderOut(None); }
        }
        #[unsafe(method(saveEditor:))]
        fn save_editor(&self, _: &AnyObject) {
            let result = self.save_form();
            match result {
                Ok(()) => {
                    if let Some(editor) = self.ivars().editor.borrow_mut().take() { editor.window.orderOut(None); }
                    self.show();
                    self.reveal_selection();
                }
                Err(error) => {
                    if let Some(editor) = self.ivars().editor.borrow().as_ref() { editor.show_error(&error); }
                }
            }
        }
        #[unsafe(method(addRule:))]
        fn add_rule(&self, _: &AnyObject) {
            if let Some(editor) = self.ivars().editor.borrow_mut().as_mut() { editor.rules.add(self); }
        }
        #[unsafe(method(removeRule:))]
        fn remove_rule(&self, sender: &NSButton) {
            if let Some(editor) = self.ivars().editor.borrow_mut().as_mut() { editor.rules.remove(sender); }
        }
        #[unsafe(method(changeRuleKind:))]
        fn change_rule_kind(&self, sender: &NSPopUpButton) {
            if let Some(editor) = self.ivars().editor.borrow().as_ref() { editor.rules.kind_changed(sender); }
        }
        #[unsafe(method(editorPage:))]
        fn editor_page(&self, sender: &NSSegmentedControl) {
            if let Some(editor) = self.ivars().editor.borrow().as_ref() { editor.show_advanced(sender.selectedSegment() == 1); }
        }
        #[unsafe(method(removeProfile:))]
        fn remove_profile(&self, _: &AnyObject) { self.remove_selected(); }
        #[unsafe(method(importSsh:))]
        fn import_ssh(&self, _: &AnyObject) { self.import(ImportSource::Ssh); }
        #[unsafe(method(importLegacy:))]
        fn import_legacy(&self, _: &AnyObject) { self.import(ImportSource::Legacy); }
        #[unsafe(method(importTunnels:))]
        fn import_tunnels(&self, _: &AnyObject) { self.import(ImportSource::Export); }
        #[unsafe(method(exportTunnels:))]
        fn export_tunnels(&self, _: &AnyObject) { self.export(false); }
        #[unsafe(method(exportSelected:))]
        fn export_selected(&self, _: &AnyObject) { self.export(true); }
        #[unsafe(method(reload:))]
        fn reload(&self, _: &AnyObject) {
            let mut state = self.ivars().workspace.borrow_mut();
            match state.store.load() {
                Ok(profiles) => {
                    let old = state.selected.and_then(|i| state.profiles.get(i)).map(|p| p.id.clone());
                    for previous in state.profiles.clone() {
                        if !profiles.iter().any(|p| p.id == previous.id) { state.manager.stop(&previous.id); }
                    }
                    state.selected = old.and_then(|id| profiles.iter().position(|p| p.id == id)).or((!profiles.is_empty()).then_some(0));
                    state.profiles = profiles;
                    state.notice = Notice::Message("已重新载入配置", "Profiles reloaded.");
                }
                Err(error) => { state.notice = Notice::Error(error); }
            }
            drop(state);
            self.refresh(true);
        }
    }
);

fn confirm(mtm: MainThreadMarker, title: &str, text: &str, button: &str) -> bool {
    let alert = NSAlert::new(mtm);
    alert.setMessageText(&string(title));
    alert.setInformativeText(&string(text));
    alert.addButtonWithTitle(&string(button));
    alert.addButtonWithTitle(&string(tr("取消", "Cancel")));
    alert.runModal() == 1000
}

impl Delegate {
    fn open_log(&self, query: Option<&str>) {
        let log = self.ivars().log.get_or_init(|| LogWindow::new(self));
        log.set_query(query.unwrap_or(""));
        log.render(&self.ivars().workspace.borrow().activity);
        log.window.makeKeyAndOrderFront(None);
    }

    fn show(&self) {
        if let Some(chrome) = self.ivars().chrome.get() {
            chrome.window.makeKeyAndOrderFront(None);
            #[allow(deprecated)]
            NSApplication::sharedApplication(self.mtm()).activateIgnoringOtherApps(true);
        }
    }

    fn refresh(&self, force: bool) {
        let Some(chrome) = self.ivars().chrome.get() else {
            return;
        };
        let mut state = self.ivars().workspace.borrow_mut();
        let Workspace {
            profiles,
            activity,
            manager,
            ..
        } = &mut *state;
        let statuses: Vec<_> = profiles.iter().map(|p| manager.status(&p.id)).collect();
        let diagnostics = manager.take_diagnostics();
        for event in &diagnostics {
            activity.record_diagnostic(event);
        }
        for (profile, status) in profiles.iter().zip(&statuses) {
            let name = &manager.active_profile(&profile.id).unwrap_or(profile).name;
            activity.observe(&profile.id, name, status);
        }
        if force || !diagnostics.is_empty() || state.statuses != statuses {
            chrome.draw(self, &state, &statuses);
            state.statuses = statuses;
            if let Some(panel) = self.ivars().command.get().filter(|p| p.window.isVisible()) {
                panel.render(&state);
            }
            if let Some(log) = self.ivars().log.get().filter(|log| log.window.isVisible()) {
                log.render(&state.activity);
            }
        }
        let Workspace {
            activity,
            selected,
            profiles,
            manager,
            sampler,
            statuses,
            ..
        } = &mut *state;
        let selection = selected.and_then(|i| Some((profiles.get(i)?, statuses.get(i)?)));
        let connected = selection.is_some_and(|(_, status)| status == "Connected");
        chrome.horizon.update(&chrome.window, connected);
        let selection = selection
            .filter(|_| connected && chrome.window.isVisible() && !chrome.window.isMiniaturized());
        let flow = selection.and_then(|(p, _)| manager.transport(&p.id));
        let sample = sampler.read(flow);
        if let Some((profile, _)) = selection {
            if let Some(elapsed) = activity.connected_for(&profile.id) {
                let secs = elapsed.as_secs();
                chrome.elapsed.setStringValue(&string(&format!(
                    "{:02}:{:02}:{:02}",
                    secs / 3600,
                    secs / 60 % 60,
                    secs % 60
                )));
            }
            let caption = if flow.is_none() || sampler.unavailable {
                tr("暂无统计数据", "Statistics unavailable")
            } else if sample.is_none() {
                tr("正在采样…", "Sampling…")
            } else {
                tr("本次连接", "This connection")
            };
            chrome.metrics.draw(sample, sampler.sampled_at(), caption);
        } else {
            chrome.metrics.clear_history();
        }
    }

    fn notice(&self, message: Notice) {
        self.ivars().workspace.borrow_mut().notice = message;
        self.refresh(true);
    }

    fn reveal_selection(&self) {
        let Some(chrome) = self.ivars().chrome.get() else {
            return;
        };
        let state = self.ivars().workspace.borrow();
        let Some(index) = state.selected else { return };
        let filter = chrome
            .sidebar
            .query
            .stringValue()
            .to_string()
            .to_lowercase();
        if !profile_matches(&state.profiles[index], filter.trim()) {
            chrome.sidebar.query.setStringValue(&string(""));
        }
        chrome.sidebar.expand(&state.profiles[index]);
        drop(state);
        self.refresh(true);
        chrome.sidebar.reveal(index);
    }

    fn set_all_running(&self, enabled: bool) {
        let mut state = self.ivars().workspace.borrow_mut();
        state.notice = Notice::None;
        if enabled {
            let Workspace {
                manager,
                profiles,
                notice,
                ..
            } = &mut *state;
            for profile in profiles {
                if let Err(error) = manager.start(profile) {
                    *notice = Notice::Error(error);
                }
            }
        } else {
            state.manager.stop_all();
        }
        drop(state);
        self.refresh(true);
    }

    fn toggle(&self, idx: usize) {
        let mut state = self.ivars().workspace.borrow_mut();
        let Some(profile) = state.profiles.get(idx).cloned() else {
            return;
        };
        if running(&state.manager.status(&profile.id)) {
            state.manager.stop(&profile.id);
            state.notice = Notice::None;
        } else {
            state.notice = match state.manager.start(&profile) {
                Ok(()) => Notice::None,
                Err(e) => Notice::Error(e),
            };
        }
        drop(state);
        self.refresh(true);
    }

    fn edit(&self, idx: Option<usize>) {
        self.open_editor(|| {
            let profile =
                idx.and_then(|i| self.ivars().workspace.borrow().profiles.get(i).cloned());
            Editor::new(self, profile)
        });
    }

    fn open_editor(&self, create: impl FnOnce() -> Editor) {
        if let Some(open) = self
            .ivars()
            .editor
            .borrow()
            .as_ref()
            .filter(|e| e.window.isVisible())
        {
            open.window.makeKeyAndOrderFront(None);
            return;
        }
        let editor = create();
        editor.window.makeKeyAndOrderFront(None);
        #[allow(deprecated)]
        NSApplication::sharedApplication(self.mtm()).activateIgnoringOtherApps(true);
        *self.ivars().editor.borrow_mut() = Some(editor);
    }

    fn save_form(&self) -> Result<(), String> {
        let form = self.ivars().editor.borrow();
        let editor = form.as_ref().ok_or("编辑窗口已关闭")?;
        let mut updated = editor.profile()?;
        let mut state = self.ivars().workspace.borrow_mut();
        let original = state.profiles.iter().position(|p| p.id == updated.id);
        if original.and_then(|index| state.profiles.get(index)) != editor.original() {
            return Err("此隧道已更改。请取消编辑，重新打开最新配置。".into());
        }
        let secret = editor.secret().stringValue().to_string();
        let mut new_account = None;
        if !secret.is_empty() {
            let account = format!("rust-{}", Profile::default().id);
            crate::credentials::save(&account, &secret)?;
            updated.credential = Some(account.clone());
            new_account = Some(account);
        }
        let mut profiles = state.profiles.clone();
        let index = original.unwrap_or(profiles.len());
        if original.is_some() {
            profiles[index] = updated;
        } else {
            profiles.push(updated);
        }
        if let Err(reason) = state.store.save(&profiles) {
            if let Some(account) = new_account {
                crate::credentials::discard_new(&account)
                    .map_err(|_| format!("{reason}；新建的钥匙串记录清理失败"))?;
            }
            return Err(reason);
        }
        let id = &profiles[index].id;
        let needs_restart = running(&state.manager.status(id));
        state.profiles = profiles;
        state.selected = Some(index);
        state.notice = if needs_restart {
            Notice::Message(
                "配置已保存，重新连接后生效",
                "Saved. Changes take effect when you reconnect.",
            )
        } else {
            Notice::Message("配置已保存", "Profile saved.")
        };
        Ok(())
    }

    fn remove_selected(&self) {
        let selected = {
            let state = self.ivars().workspace.borrow();
            state.selected.and_then(|i| state.profiles.get(i)).cloned()
        };
        let Some(profile) = selected else {
            return;
        };
        if !confirm(
            self.mtm(),
            &match lang() {
                Lang::Zh => format!("移除“{}”？", profile.name),
                Lang::En => format!("Remove “{}”?", profile.name),
            },
            tr(
                "将停止这条隧道并从 TunnelWing 的配置列表移除。",
                "This will stop the tunnel and remove it from TunnelWing.",
            ),
            tr("移除", "Remove"),
        ) {
            return;
        }
        let mut state = self.ivars().workspace.borrow_mut();
        let profiles: Vec<_> = state
            .profiles
            .iter()
            .filter(|p| p.id != profile.id)
            .cloned()
            .collect();
        match state.store.save(&profiles) {
            Ok(()) => {
                state.manager.stop(&profile.id);
                state.activity.forget(&profile.id);
                state.profiles = profiles;
                state.selected = (!state.profiles.is_empty()).then_some(0);
                state.notice = Notice::Message("隧道已移除", "Tunnel removed.");
            }
            Err(error) => state.notice = Notice::Error(error),
        }
        drop(state);
        self.refresh(true);
    }
}

pub fn run() -> Result<(), String> {
    let mtm = MainThreadMarker::new().ok_or("TunnelWing must start on the main thread")?;
    let app = NSApplication::sharedApplication(mtm);
    app.setActivationPolicy(NSApplicationActivationPolicy::Regular);
    let mut store = Store::open()?;
    i18n::initialize(store.directory());
    let profiles = store
        .load()
        .map_err(|error| i18n::error_text(&error, lang()))?;
    let selected = (!profiles.is_empty()).then_some(0);
    let ivars = Ivars {
        workspace: RefCell::new(Workspace {
            store,
            activity: Activity::default(),
            profiles,
            selected,
            manager: Manager::new(),
            statuses: vec![],
            sampler: Sampler::default(),
            notice: Notice::None,
        }),
        chrome: OnceCell::new(),
        editor: RefCell::new(None),
        log: OnceCell::new(),
        command: OnceCell::new(),
    };
    let this = Delegate::alloc(mtm).set_ivars(ivars);
    let delegate: Object<Delegate> = unsafe { msg_send![super(this), init] };
    app.setDelegate(Some(ProtocolObject::from_ref(&*delegate)));
    app.run();
    Ok(())
}

#[cfg(test)]
mod profile_display_tests {
    use super::*;

    #[test]
    fn search_selects_only_a_single_identifiable_tunnel() {
        let profiles = [
            Profile {
                name: "West".into(),
                host: "common.example".into(),
                ..Profile::default()
            },
            Profile {
                name: "East".into(),
                host: "common.example".into(),
                tags: vec!["Warehouse".into()],
                ..Profile::default()
            },
        ];
        assert_eq!(unique_match(&profiles, "west"), Some(0));
        assert_eq!(unique_match(&profiles, "  warehouse "), Some(1));
        assert_eq!(unique_match(&profiles, "example"), None);
        assert_eq!(unique_match(&profiles, "unknown"), None);
        assert_eq!(unique_match(&profiles[..1], "  "), None);
        assert_eq!(unique_match(&[], "east"), None);
    }

    #[test]
    fn background_tint_follows_the_enabled_on_switch() {
        for (key_window, enabled, state, expected) in [
            (false, true, NSControlStateValueOn, true),
            (true, true, NSControlStateValueOn, false),
            (false, false, NSControlStateValueOn, false),
            (false, true, NSControlStateValueOff, false),
            (false, true, NSControlStateValueMixed, false),
        ] {
            assert_eq!(
                InactiveSwitchTint::should_show(key_window, enabled, state),
                expected
            );
        }
    }

    #[test]
    fn disconnecting_one_tunnel_keeps_the_switch_on_until_the_last_stops() {
        let mut statuses = ["Connected".into(), "Connected".into()];
        assert!(any_running(&statuses));
        statuses[0] = "Idle".into();
        assert!(any_running(&statuses));
        statuses[1] = "Idle".into();
        assert!(!any_running(&statuses));
    }

    #[test]
    fn pending_connections_count_for_the_switch_but_failures_alone_do_not() {
        for active in ["Connecting", "Connected", "Reconnecting"] {
            assert!(any_running(&[active.into(), "Failed: refused".into()]));
        }
        assert!(!any_running(&[]));
        assert!(!any_running(&["Idle".into(), "Failed: refused".into()]));
        assert!(!any_running(&["Failed: refused".into()]));
    }

    #[test]
    fn status_dot_turns_green_only_after_confirmation() {
        for status in ["Idle", "Connecting"] {
            assert_eq!(status_color(status), NSColor::systemGrayColor());
        }
        assert_eq!(status_color("Reconnecting"), NSColor::systemRedColor());
        assert_eq!(status_color("Connected"), NSColor::systemGreenColor());
        assert_eq!(
            status_color("Failed: setup timed out"),
            NSColor::systemRedColor()
        );
    }

    #[test]
    fn configured_rows_keep_ipv6_and_auto_ports_in_their_columns() {
        let mut rule = Forward {
            kind: ForwardKind::Remote,
            bind: "::1".into(),
            port: 0,
            target: "[fd00::2]".into(),
            target_port: 443,
        };
        assert_eq!(
            forward_label(&rule),
            format!(
                "{}\t[::1]:{}\t→ [fd00::2]:443",
                tr("远程", "Remote"),
                tr("自动", "auto")
            )
        );
        rule.kind = ForwardKind::Dynamic;
        rule.port = 1080;
        assert_eq!(forward_label(&rule), "SOCKS\t[::1]:1080");
    }
}
