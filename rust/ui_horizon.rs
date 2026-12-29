//! Silent, local renders of the daylight and starlight scenes. The first frame
//! is the bright, frozen state for Reduce Motion. No tunnel data enters the movies.
use super::*;
use objc2::class;
use objc2_foundation::{NSBundle, NSURL};
use std::path::PathBuf;

#[link(name = "AVFoundation", kind = "framework")]
unsafe extern "C" {
    static AVLayerVideoGravityResize: &'static NSString;
}

fn movie_url(dark: bool) -> Option<Object<NSURL>> {
    let name = if dark {
        "horizon-dark"
    } else {
        "horizon-light"
    };
    let bundle = NSBundle::mainBundle();
    if let Some(url) =
        bundle.URLForResource_withExtension(Some(&string(name)), Some(&string("mp4")))
    {
        return Some(url);
    }
    // Cargo runs the unbundled binary with the package root in its environment.
    if bundle.bundleIdentifier().is_some() {
        return None;
    }
    let root = std::env::var_os("CARGO_MANIFEST_DIR")
        .map(PathBuf::from)
        .or_else(|| {
            std::env::current_exe()
                .ok()?
                .ancestors()
                .nth(3)
                .map(PathBuf::from)
        })?;
    let file = root.join("assets").join(format!("{name}.mp4"));
    file.is_file()
        .then(|| NSURL::from_file_path(file))
        .flatten()
}

struct Playback {
    host: Object<NSView>,
    player: Object<NSObject>,
    _looper: Object<NSObject>,
    dark: bool,
    playing: bool,
}

impl Playback {
    fn new(parent: &NSView, dark: bool) -> Option<Self> {
        let url = movie_url(dark)?;
        let host = NSView::initWithFrame(NSView::alloc(parent.mtm()), parent.bounds());
        host.setAccessibilityElement(false);
        // AVPlayerLooper owns the queued copies. Retain it for the lifetime of
        // this layer, which is hosted in a dedicated, otherwise empty NSView.
        unsafe {
            let player: Object<NSObject> = msg_send![class!(AVQueuePlayer), new];
            let _: () = msg_send![&*player, setMuted: true];
            let _: () = msg_send![&*player, setPreventsDisplaySleepDuringVideoPlayback: false];
            let item: Object<NSObject> = msg_send![class!(AVPlayerItem), playerItemWithURL: &*url];
            let looper: Object<NSObject> = msg_send![class!(AVPlayerLooper), playerLooperWithPlayer: &*player, templateItem: &*item];
            let layer: Object<_> =
                msg_send![class!(AVPlayerLayer), playerLayerWithPlayer: &*player];
            let _: () = msg_send![&*layer, setVideoGravity: AVLayerVideoGravityResize];
            host.setLayer(Some(&*layer));
            host.setWantsLayer(true);
            add(parent, &host);
            Some(Self {
                host,
                player,
                _looper: looper,
                dark,
                playing: false,
            })
        }
    }

    fn play(&mut self, active: bool) {
        if self.playing != active {
            // The sole player is an AVQueuePlayer created above on the main thread.
            unsafe {
                if active {
                    let _: () = msg_send![&*self.player, play];
                } else {
                    let _: () = msg_send![&*self.player, pause];
                }
            }
            self.playing = active;
        }
    }
}

impl Drop for Playback {
    fn drop(&mut self) {
        self.play(false);
        self.host.removeFromSuperview();
    }
}

pub(super) struct Horizon {
    container: Object<NSView>,
    playback: RefCell<Option<Playback>>,
}

impl Horizon {
    pub fn new(parent: &NSView) -> Self {
        let container = NSView::initWithFrame(NSView::alloc(parent.mtm()), parent.bounds());
        container.setAutoresizingMask(
            NSAutoresizingMaskOptions::ViewWidthSizable
                | NSAutoresizingMaskOptions::ViewHeightSizable,
        );
        container.setClipsToBounds(true);
        container.setAccessibilityElement(false);
        add(parent, &container);
        Self {
            container,
            playback: RefCell::default(),
        }
    }

    pub fn layout(&self) {
        if let Some(clip) = self.playback.borrow().as_ref() {
            clip.host
                .setFrame(movie_frame(self.container.bounds().size));
        }
    }

    pub fn visibility_changed(&self, window: &NSWindow) {
        if let Ok(mut playback) = self.playback.try_borrow_mut()
            && let Some(clip) = playback.as_mut()
        {
            clip.play(
                visible(window)
                    && !NSWorkspace::sharedWorkspace().accessibilityDisplayShouldReduceMotion(),
            );
        }
    }

    pub fn update(&self, window: &NSWindow, connected: bool) {
        let mut playback = self.playback.borrow_mut();
        let workspace = NSWorkspace::sharedWorkspace();
        if !connected || workspace.accessibilityDisplayShouldIncreaseContrast() {
            *playback = None;
            return;
        }
        if !visible(window) {
            if let Some(clip) = playback.as_mut() {
                clip.play(false);
            }
            return;
        }
        let dark = is_dark(&window.effectiveAppearance());
        if playback.as_ref().is_none_or(|p| p.dark != dark) {
            *playback = Playback::new(&self.container, dark);
            if let Some(clip) = playback.as_ref() {
                clip.host
                    .setFrame(movie_frame(self.container.bounds().size));
            }
        }
        if let Some(clip) = playback.as_mut() {
            clip.play(!workspace.accessibilityDisplayShouldReduceMotion());
        }
    }
}

fn visible(window: &NSWindow) -> bool {
    window.isVisible()
        && !window.isMiniaturized()
        && window
            .occlusionState()
            .contains(NSWindowOcclusionState::Visible)
}

// Keep the vanishing point near the upper right when the window changes shape.
fn movie_frame(size: NSSize) -> NSRect {
    let w = size.width.max(size.height * 844. / 706.);
    let h = w * 706. / 844.;
    // Crop a little of the sky above the horizon on wide displays so
    // the bright core does not drop into the transfer statistics.
    let crop = ((h - size.height.min(706.)) * 0.15).clamp(0., (h - size.height).max(0.));
    rect((size.width - w) * 0.76, size.height - h + crop, w, h)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn movie_fills_the_inspector_without_stretching_the_star() {
        for (w, h) in [(844., 706.), (504., 440.), (640., 900.), (1250., 540.)] {
            let r = movie_frame(NSSize::new(w, h));
            assert!(r.origin.x <= 0. && r.origin.y <= 0.0001);
            assert!(r.origin.x + r.size.width >= w && r.origin.y + r.size.height >= h - 0.0001);
            assert!((r.size.width / r.size.height - 844. / 706.).abs() < 1e-6);
            assert!((r.origin.x + r.size.width * 0.76 - w * 0.76).abs() < 1e-6);
        }
    }
}
