use super::*;
use block2::RcBlock;
use objc2::AnyThread;
use objc2_foundation::NSData;
use std::ptr::NonNull;

pub(super) fn is_dark(appearance: &NSAppearance) -> bool {
    // These are AppKit's immutable appearance constants.
    unsafe {
        let choices = NSArray::from_slice(&[NSAppearanceNameAqua, NSAppearanceNameDarkAqua]);
        appearance
            .bestMatchFromAppearancesWithNames(&choices)
            .is_some_and(|name| name.isEqualToString(NSAppearanceNameDarkAqua))
    }
}

pub(super) fn tint(day: u32, night: u32) -> Object<NSColor> {
    let provider = RcBlock::new(move |appearance: NonNull<NSAppearance>| {
        // AppKit supplies the appearance for this drawing pass.
        let hex = if is_dark(unsafe { appearance.as_ref() }) {
            night
        } else {
            day
        };
        let channel = |offset: u32| ((hex >> offset) & 255) as f64 / 255.;
        let color =
            NSColor::colorWithSRGBRed_green_blue_alpha(channel(16), channel(8), channel(0), 1.);
        NonNull::new(Retained::autorelease_ptr(color)).unwrap()
    });
    // The provider returns an autoreleased NSColor and captures only RGB values.
    unsafe { NSColor::colorWithName_dynamicProvider(None, &provider) }
}

pub(super) fn ink() -> Object<NSColor> {
    tint(0x243550, 0xeff4ff)
}
pub(super) fn secondary() -> Object<NSColor> {
    tint(0x4b617e, 0xb7c6e0)
}
pub(super) fn accent() -> Object<NSColor> {
    tint(0x3965a1, 0xaecfff)
}
pub(super) fn rule(parent: &NSView, frame: NSRect) -> Object<NSBox> {
    rounded_fill(
        parent,
        frame,
        0.,
        &tint(0x39527c, 0xc1d4ff).colorWithAlphaComponent(0.15),
    )
}

pub(super) fn text(
    parent: &NSView,
    value: &str,
    frame: NSRect,
    size: f64,
    bold: bool,
) -> Object<NSTextField> {
    let field = NSTextField::labelWithString(&string(value), parent.mtm());
    field.setFrame(frame);
    field.setFont(Some(&NSFont::systemFontOfSize_weight(
        size,
        if bold { 0.27 } else { 0. },
    )));
    field.setUsesSingleLineMode(true);
    add(parent, &field);
    field.setMaximumNumberOfLines(1);
    field.setLineBreakMode(NSLineBreakMode::ByTruncatingTail);
    field.setTextColor(Some(&ink()));
    field
}

pub(super) fn symbol(name: &str) -> Option<Object<NSImage>> {
    NSImage::imageWithSystemSymbolName_accessibilityDescription(&string(name), None)
}

pub(super) fn passage_mark(size: f64) -> Option<Object<NSImage>> {
    let data = NSData::with_bytes(include_bytes!("../assets/Passage.svg"));
    let image = NSImage::initWithData(NSImage::alloc(), &data)?;
    image.setSize(NSSize::new(size, size));
    image.setTemplate(true);
    image.setAccessibilityDescription(Some(&string("TunnelWing")));
    Some(image)
}

pub(super) fn glyph(
    parent: &NSView,
    name: &str,
    frame: NSRect,
    color: &NSColor,
) -> Object<NSImageView> {
    tinted_image(parent, symbol(name).as_deref(), frame, color)
}

pub(super) fn tinted_image(
    parent: &NSView,
    icon: Option<&NSImage>,
    frame: NSRect,
    color: &NSColor,
) -> Object<NSImageView> {
    let image = NSImageView::initWithFrame(NSImageView::alloc(parent.mtm()), frame);
    image.setImage(icon);
    image.setImageScaling(NSImageScaling::ScaleProportionallyUpOrDown);
    image.setContentTintColor(Some(color));
    image.setAccessibilityElement(false);
    add(parent, &image);
    image
}

pub(super) fn tool(
    parent: &NSView,
    d: &Delegate,
    selector: Sel,
    icon: &str,
    frame: NSRect,
) -> Object<NSButton> {
    let button = action(parent, d, "", selector, frame);
    button.setBordered(false);
    button.setFont(Some(&NSFont::systemFontOfSize_weight(13., 0.08)));
    button.setImage(symbol(icon).as_deref());
    button.setImagePosition(NSCellImagePosition::ImageLeading);
    button.setImageHugsTitle(true);
    button.setContentTintColor(Some(&secondary()));
    button
}

pub(super) fn hint(button: &NSButton, value: &str) {
    let title = string(value);
    button.setToolTip(Some(&title));
    button.setAccessibilityLabel(Some(&title));
}
