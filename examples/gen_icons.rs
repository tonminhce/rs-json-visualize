use image::{ImageFormat, Rgba, RgbaImage};
use std::fs;
use std::path::Path;

fn blend(img: &mut RgbaImage, x: i32, y: i32, col: [u8; 4], cov: f32) {
    if x < 0 || y < 0 || x >= img.width() as i32 || y >= img.height() as i32 {
        return;
    }
    let a = (col[3] as f32 / 255.0) * cov.clamp(0.0, 1.0);
    if a <= 0.002 {
        return;
    }
    let px = img.get_pixel_mut(x as u32, y as u32);
    let da = px[3] as f32 / 255.0;
    let inv = 1.0 - a;
    let out_a = a + da * inv;
    if out_a <= 0.001 {
        return;
    }
    let r = (col[0] as f32 * a + px[0] as f32 * da * inv) / out_a;
    let g = (col[1] as f32 * a + px[1] as f32 * da * inv) / out_a;
    let b = (col[2] as f32 * a + px[2] as f32 * da * inv) / out_a;
    *px = Rgba([
        r.round().clamp(0.0, 255.0) as u8,
        g.round().clamp(0.0, 255.0) as u8,
        b.round().clamp(0.0, 255.0) as u8,
        (out_a * 255.0).round().clamp(0.0, 255.0) as u8,
    ]);
}

fn fill_rounded_square(img: &mut RgbaImage, rad: f32, col: [u8; 4], border: [u8; 4]) {
    let n = img.width() as f32;
    let half = n * 0.5;
    let inner = half - rad - 0.5;
    for y in 0..img.height() as i32 {
        let cy = y as f32 + 0.5 - half;
        for x in 0..img.width() as i32 {
            let cx = x as f32 + 0.5 - half;
            let qx = cx.abs() - inner;
            let qy = cy.abs() - inner;
            let dist =
                (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt() + qx.max(qy).min(0.0) - rad;
            let fill_cov = (0.5 - dist).clamp(0.0, 1.0);
            if fill_cov > 0.0 {
                blend(img, x, y, col, fill_cov);
                let ring_cov = (0.85 - (dist + 0.6).abs()).clamp(0.0, 1.0);
                if ring_cov > 0.0 {
                    blend(img, x, y, border, ring_cov);
                }
            }
        }
    }
}

fn draw_segment(img: &mut RgbaImage, x0: f32, y0: f32, x1: f32, y1: f32, thick: f32, col: [u8; 4]) {
    let vx = x1 - x0;
    let vy = y1 - y0;
    let len_sq = vx * vx + vy * vy;
    if len_sq <= 1e-6 {
        return;
    }
    let half_t = thick * 0.5;
    for y in 0..img.height() as i32 {
        let cy = y as f32 + 0.5;
        for x in 0..img.width() as i32 {
            let cx = x as f32 + 0.5;
            let t = (((cx - x0) * vx + (cy - y0) * vy) / len_sq).clamp(0.0, 1.0);
            let px = x0 + t * vx;
            let py = y0 + t * vy;
            let dist = ((cx - px).powi(2) + (cy - py).powi(2)).sqrt() - half_t;
            let cov = (0.6 - dist).clamp(0.0, 1.0);
            if cov > 0.0 {
                blend(img, x, y, col, cov);
            }
        }
    }
}

fn draw_circle(img: &mut RgbaImage, cx0: f32, cy0: f32, r: f32, col: [u8; 4]) {
    for y in 0..img.height() as i32 {
        let cy = y as f32 + 0.5;
        for x in 0..img.width() as i32 {
            let cx = x as f32 + 0.5;
            let dist = ((cx - cx0).powi(2) + (cy - cy0).powi(2)).sqrt() - r;
            let cov = (0.6 - dist).clamp(0.0, 1.0);
            if cov > 0.0 {
                blend(img, x, y, col, cov);
            }
        }
    }
}

fn render_icon(size: u32) -> RgbaImage {
    let mut img = RgbaImage::from_pixel(size, size, Rgba([0, 0, 0, 0]));
    let s = size as f32;

    // Precision Graphite dark surface (#191A1D) + hairline border (#34373D)
    fill_rounded_square(
        &mut img,
        s * 0.21,
        [0x19, 0x1A, 0x1D, 255],
        [0x41, 0x45, 0x4E, 210],
    );

    let p_root = (s * 0.28, s * 0.50);
    let p_top = (s * 0.72, s * 0.30);
    let p_bot = (s * 0.72, s * 0.70);

    let line_w = (s * 0.095).max(1.4);
    draw_segment(
        &mut img,
        p_root.0,
        p_root.1,
        p_top.0,
        p_top.1,
        line_w,
        [0x6E, 0x73, 0x80, 255],
    );
    draw_segment(
        &mut img,
        p_root.0,
        p_root.1,
        p_bot.0,
        p_bot.1,
        line_w,
        [0x6E, 0x73, 0x80, 255],
    );

    let r_node = (s * 0.14).max(2.0);
    // Semantic Precision Graphite node accents: periwinkle (#AABAF1), sage (#86B99A), ochre (#D3B285)
    draw_circle(
        &mut img,
        p_root.0,
        p_root.1,
        r_node,
        [0xAA, 0xBA, 0xF1, 255],
    );
    draw_circle(&mut img, p_top.0, p_top.1, r_node, [0x86, 0xB9, 0x9A, 255]);
    draw_circle(&mut img, p_bot.0, p_bot.1, r_node, [0xD3, 0xB2, 0x85, 255]);

    img
}

fn save_icon(path: &Path, size: u32) {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).expect("create icon parent dir");
    }
    let img = render_icon(size);
    img.save_with_format(path, ImageFormat::Png)
        .expect("save icon PNG");
}

fn main() {
    for size in [16_u32, 32, 48, 128] {
        save_icon(Path::new(&format!("web/icons/icon-{size}.png")), size);
        save_icon(
            Path::new(&format!("chrome-extension/icons/icon-{size}.png")),
            size,
        );
    }
    save_icon(Path::new("vscode-extension/assets/icon.png"), 128);
    println!("Generated crisp geometric icons for web, chrome-extension, and vscode-extension.");
}
