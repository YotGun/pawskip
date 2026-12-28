//! The icon in the tray, with the same menu as on the other systems.
use super::{cmd, files, Line, Word};
use ksni::{
    blocking::{Handle, TrayMethods},
    menu::StandardItem,
    MenuItem, OfflineReason, Tray,
};
use tiny_skia::{FilterQuality, Pixmap, PixmapPaint, Transform};

/// The icon of the program at any size.
pub fn picture(size: u32) -> Pixmap {
    let icon = Pixmap::decode_png(files::ICON).unwrap();
    let mut out = Pixmap::new(size, size).unwrap();
    let scale = size as f32 / icon.width() as f32;
    let paint = PixmapPaint {
        quality: FilterQuality::Bicubic,
        ..PixmapPaint::default()
    };
    let shrink = Transform::from_scale(scale, scale);
    // Halving first keeps thin lines smooth.
    if scale <= 0.5 {
        let half = picture(size * 2);
        let shrink = Transform::from_scale(0.5, 0.5);
        out.draw_pixmap(0, 0, half.as_ref(), &paint, shrink, None);
    } else {
        out.draw_pixmap(0, 0, icon.as_ref(), &paint, shrink, None);
    }
    out
}

struct Paw {
    line: Line,
    paused: bool,
    icons: Vec<ksni::Icon>,
}
impl Tray for Paw {
    fn id(&self) -> String {
        files::NAME.into()
    }
    fn title(&self) -> String {
        "Pawskip".into()
    }
    fn tool_tip(&self) -> ksni::ToolTip {
        ksni::ToolTip {
            title: "Pawskip".into(),
            ..Default::default()
        }
    }
    fn icon_pixmap(&self) -> Vec<ksni::Icon> {
        self.icons.clone()
    }
    fn activate(&mut self, _x: i32, _y: i32) {
        self.line.say(Word::Show);
    }
    fn menu(&self) -> Vec<MenuItem<Self>> {
        let item = |label: &str, say: fn() -> Word| {
            MenuItem::Standard(StandardItem {
                label: label.into(),
                activate: Box::new(move |own: &mut Self| own.line.say(say())),
                ..Default::default()
            })
        };
        vec![
            item("Open Pawskip", || Word::Show),
            item(if self.paused { "Resume" } else { "Pause" }, || Word::Pause),
            MenuItem::Separator,
            item("Quit Pawskip", || Word::Quit),
        ]
    }
    fn watcher_online(&self) {
        self.line.say(Word::Tray(true));
    }
    fn watcher_offline(&self, _: OfflineReason) -> bool {
        self.line.say(Word::Tray(false));
        true
    }
}

pub struct Icon(Handle<Paw>);
impl Icon {
    pub fn new(line: Line) -> Option<Self> {
        let icons = [22, 32, 48, 64].map(|size| {
            let mut data = vec![];
            for p in picture(size).pixels() {
                let p = p.demultiply();
                data.extend([p.alpha(), p.red(), p.green(), p.blue()]);
            }
            let side = size as i32;
            ksni::Icon {
                width: side,
                height: side,
                data,
            }
        });
        let paw = Paw {
            line: line.clone(),
            paused: false,
            icons: icons.into(),
        };
        let icon = paw.assume_sni_available(true).spawn();
        if icon.is_err() {
            line.say(Word::Tray(false));
        }
        icon.ok().map(Self)
    }
    /// Follows a pause from somewhere else.
    pub fn refresh(&self) {
        let paused = cmd(10) != 0;
        self.0.update(|own| own.paused = paused);
    }
}
