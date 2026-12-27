use crate::{draw::*, model::Settings, pet};
use tiny_skia::Pixmap;
fn icon(size: u32, mac: bool) -> Pixmap {
    let mut pix = Pixmap::new(size, size).unwrap();
    let unit = size as f32 / 128.;
    let mut c = Canvas::new(&mut pix, unit);
    let inset = if mac { 106. / 128. } else { 1. };
    let edge = 64. * (1. - inset);
    let mut p = c.at(edge, edge, inset);
    p.rect(0., 0., 128., 128., 30., 0xfaf2e6);
    p.rect(5., 5., 118., 118., 26., 0xb9d6dc);
    pet::portrait(
        &mut pix,
        Settings::default(),
        (size as f32 * 0.5, unit * 66.),
        2. * unit * inset,
    );
    pix
}

#[test]
#[ignore = "Regenerate distribution icons"]
fn icons() {
    let dir = "target/Pawskip.iconset";
    std::fs::create_dir_all(dir).unwrap();
    for s in [16, 32, 128, 256, 512] {
        for (suffix, mul) in [("", 1), ("@2x", 2)] {
            icon(s * mul, true)
                .save_png(format!("{dir}/icon_{s}x{s}{suffix}.png"))
                .unwrap();
        }
    }
    let sizes = [16u32, 20, 24, 32, 40, 48, 64, 128, 256];
    let mut ico = vec![0, 0, 1, 0, sizes.len() as u8, 0];
    let mut data = vec![];
    for s in sizes {
        let png = icon(s, false).encode_png().unwrap();
        ico.extend_from_slice(&[s as u8, s as u8, 0, 0, 1, 0, 32, 0]);
        ico.extend_from_slice(&(png.len() as u32).to_le_bytes());
        ico.extend_from_slice(&((6 + 16 * sizes.len() + data.len()) as u32).to_le_bytes());
        data.extend_from_slice(&png);
    }
    ico.extend_from_slice(&data);
    std::fs::write("assets/Pawskip.ico", ico).unwrap();
}
