// SPDX-License-Identifier: GPL-3.0-or-later
//
// The X11 root-window wallpaper, in pure Rust (x11rb's RustConnection, no
// libX11): what `feh --bg-fill` did for LeftWM. The image is scaled to cover
// each RandR monitor, drawn into one pixmap the size of the screen, and left
// behind with RetainPermanent so it outlives this process. The pixmap's id is
// published in `_XROOTPMAP_ID` / `ESETROOT_PMAP_ID`, the convention
// compositors and pseudo-transparent terminals read, and the previous setter's
// retained resources are freed first so repeated runs do not leak pixmaps.
//
// Serial by design (Standard §3.2): one decode and one resize per monitor,
// then a single upload. The resize is the only heavy step and runs once per
// login; a thread pool would add more start-up cost than it saves.

use anyhow::{Context as _, Result, bail};
use image::DynamicImage;
use image::imageops::FilterType;
use x11rb::connection::Connection as _;
use x11rb::protocol::randr::ConnectionExt as _;
use x11rb::protocol::xproto::{
    AtomEnum, ChangeWindowAttributesAux, CloseDown, ConnectionExt as _, CreateGCAux, ImageFormat,
    ImageOrder, PropMode,
};
use x11rb::wrapper::ConnectionExt as _;

/// A rectangle on the root window, in pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

/// The fixed part of a `PutImage` request: X11's 24-byte request header.
const PUT_IMAGE_HEADER: usize = 24;

/// Paint the root window: `image` covering every monitor, or the solid
/// `fill` colour alone when `image` is `None`. Pixels a monitor layout leaves
/// uncovered are `fill` too.
pub fn set_root(image: Option<&DynamicImage>, fill: (u8, u8, u8)) -> Result<Vec<Rect>> {
    let (conn, screen_num) =
        x11rb::connect(None).context("cannot connect to the X server ($DISPLAY)")?;
    let setup = conn.setup();
    let screen = setup
        .roots
        .get(screen_num)
        .context("the X server reported no such screen")?;
    let root = screen.root;
    let (width, height) = (screen.width_in_pixels, screen.height_in_pixels);
    let depth = screen.root_depth;
    if width == 0 || height == 0 {
        bail!("the X server reports a {width}x{height} screen");
    }

    let format = setup
        .pixmap_formats
        .iter()
        .find(|f| f.depth == depth)
        .context("the X server lists no pixmap format for the root depth")?;
    if format.bits_per_pixel != 32 || !(depth == 24 || depth == 32) {
        bail!(
            "unsupported root visual: depth {depth}, {} bits per pixel (Cyclorama draws 24/32-bit TrueColor)",
            format.bits_per_pixel
        );
    }
    let visual = screen
        .allowed_depths
        .iter()
        .flat_map(|d| d.visuals.iter())
        .find(|v| v.visual_id == screen.root_visual)
        .context("the root visual is not listed")?;
    // A 32-bit (ARGB) root visual: the bits outside the colour masks are
    // alpha, and must be opaque or a compositor shows the wallpaper as clear.
    let alpha = if depth == 32 {
        !(visual.red_mask | visual.green_mask | visual.blue_mask)
    } else {
        0
    };
    let masks = Masks::new(visual.red_mask, visual.green_mask, visual.blue_mask, alpha);
    let little = setup.image_byte_order == ImageOrder::LSB_FIRST;

    let monitors = monitors(&conn, root).unwrap_or_default();
    let screen_rect = Rect {
        x: 0,
        y: 0,
        width: u32::from(width),
        height: u32::from(height),
    };
    let monitors = if monitors.is_empty() {
        vec![screen_rect]
    } else {
        monitors
    };

    let mut canvas = Canvas::new(width, height, masks.pack(fill), little);
    if let Some(img) = image {
        for m in &monitors {
            let scaled = img
                .resize_to_fill(m.width, m.height, FilterType::Lanczos3)
                .to_rgb8();
            canvas.blit(&scaled, m.x, m.y, &masks);
        }
    }

    let pixmap = upload(&conn, root, depth, width, &canvas.data)?;
    install(&conn, root, pixmap)?;
    Ok(monitors)
}

/// Upload `data` (rows of `width` 32-bit pixels) into a new pixmap.
///
/// Every request is checked: an X error (Alloc on a huge screen, Match on
/// an odd visual) must stop us before the old wallpaper is freed.
fn upload(
    conn: &impl x11rb::connection::Connection,
    root: u32,
    depth: u8,
    width: u16,
    data: &[u8],
) -> Result<u32> {
    let row_bytes = usize::from(width) * 4;
    let height = u16::try_from(data.len() / row_bytes).context("screen taller than X11 allows")?;
    let pixmap = conn.generate_id()?;
    conn.create_pixmap(depth, pixmap, root, width, height)?
        .check()?;
    let gc = conn.generate_id()?;
    conn.create_gc(gc, pixmap, &CreateGCAux::new())?.check()?;
    let budget = conn
        .maximum_request_bytes()
        .saturating_sub(PUT_IMAGE_HEADER);
    let rows_per_chunk = (budget / row_bytes).clamp(1, usize::from(u16::MAX));
    for (i, chunk) in data.chunks(rows_per_chunk * row_bytes).enumerate() {
        let rows = u16::try_from(chunk.len() / row_bytes).context("chunk height overflow")?;
        let y = i16::try_from(i * rows_per_chunk).context("screen taller than X11 coordinates")?;
        conn.put_image(
            ImageFormat::Z_PIXMAP,
            pixmap,
            gc,
            width,
            rows,
            0,
            y,
            0,
            depth,
            chunk,
        )?
        .check()?;
    }
    conn.free_gc(gc)?.check()?;

    Ok(pixmap)
}

/// Make `pixmap` the root background and publish it, then free the previous
/// setter's pixmap and keep ours past this process.
fn install(conn: &impl x11rb::connection::Connection, root: u32, pixmap: u32) -> Result<()> {
    let atom = |name: &[u8]| -> Result<u32> { Ok(conn.intern_atom(false, name)?.reply()?.atom) };
    let xroot = atom(b"_XROOTPMAP_ID")?;
    let eset = atom(b"ESETROOT_PMAP_ID")?;
    let read = |prop: u32| -> Option<u32> {
        conn.get_property(false, root, prop, AtomEnum::PIXMAP, 0, 1)
            .ok()?
            .reply()
            .ok()?
            .value32()?
            .next()
    };
    let (old_xroot, old_eset) = (read(xroot), read(eset));

    conn.change_property32(PropMode::REPLACE, root, xroot, AtomEnum::PIXMAP, &[pixmap])?
        .check()?;
    conn.change_property32(PropMode::REPLACE, root, eset, AtomEnum::PIXMAP, &[pixmap])?
        .check()?;
    conn.change_window_attributes(
        root,
        &ChangeWindowAttributesAux::new().background_pixmap(pixmap),
    )?
    .check()?;
    conn.clear_area(false, root, 0, 0, 0, 0)?.check()?;

    // Only now that the new pixmap is on the root, free the previous setter's
    // retained one, as feh and hsetroot do: only when both properties agree
    // (a setter that left them different does not expect it), and never id 0
    // — KillClient(0) is AllTemporary and would kill every retained client.
    if let Some(old) = old_eset
        && old_xroot == Some(old)
        && old != 0
        && old != pixmap
    {
        // An error only means that client is already gone.
        let _ = conn
            .kill_client(old)
            .map(x11rb::cookie::VoidCookie::ignore_error);
    }
    conn.set_close_down_mode(CloseDown::RETAIN_PERMANENT)?
        .check()?;
    // A round trip: every request above has been processed before we exit.
    conn.get_input_focus()?.reply()?;
    Ok(())
}

fn monitors(conn: &impl x11rb::connection::Connection, root: u32) -> Result<Vec<Rect>> {
    let reply = conn.randr_get_monitors(root, true)?.reply()?;
    Ok(reply
        .monitors
        .iter()
        .filter(|m| m.width > 0 && m.height > 0)
        .map(|m| Rect {
            x: i32::from(m.x),
            y: i32::from(m.y),
            width: u32::from(m.width),
            height: u32::from(m.height),
        })
        .collect())
}

/// Channel positions of a `TrueColor` visual.
#[derive(Debug, Clone, Copy)]
struct Masks {
    red: u32,
    green: u32,
    blue: u32,
    /// Bits set in every pixel: the alpha channel of a 32-bit visual.
    alpha: u32,
}

impl Masks {
    const fn new(red: u32, green: u32, blue: u32, alpha: u32) -> Self {
        Self {
            red,
            green,
            blue,
            alpha,
        }
    }

    /// One 8-bit channel spread over `mask` (top bits kept for a narrower
    /// mask, as X does).
    fn place(value: u8, mask: u32) -> u32 {
        if mask == 0 {
            return 0;
        }
        let shift = mask.trailing_zeros();
        let bits = (mask >> shift).count_ones().min(8);
        (u32::from(value) >> (8 - bits)) << shift
    }

    fn pack(&self, (r, g, b): (u8, u8, u8)) -> u32 {
        Self::place(r, self.red)
            | Self::place(g, self.green)
            | Self::place(b, self.blue)
            | self.alpha
    }
}

/// A `ZPixmap` image the size of the screen, 32 bits per pixel.
#[derive(Debug)]
struct Canvas {
    width: usize,
    height: usize,
    little: bool,
    data: Vec<u8>,
}

impl Canvas {
    fn new(width: u16, height: u16, fill: u32, little: bool) -> Self {
        let (w, h) = (usize::from(width), usize::from(height));
        let px = if little {
            fill.to_le_bytes()
        } else {
            fill.to_be_bytes()
        };
        Self {
            width: w,
            height: h,
            little,
            data: px.repeat(w * h),
        }
    }

    /// Copy `img` with its top-left corner at `(x, y)`, clipped to the
    /// canvas (a monitor may extend past the screen during a mode change).
    fn blit(&mut self, img: &image::RgbImage, x: i32, y: i32, masks: &Masks) {
        for (ix, iy, p) in img.enumerate_pixels() {
            let (Ok(cx), Ok(cy)) = (
                usize::try_from(i64::from(x) + i64::from(ix)),
                usize::try_from(i64::from(y) + i64::from(iy)),
            ) else {
                continue;
            };
            if cx >= self.width || cy >= self.height {
                continue;
            }
            let v = masks.pack((p[0], p[1], p[2]));
            let bytes = if self.little {
                v.to_le_bytes()
            } else {
                v.to_be_bytes()
            };
            let at = (cy * self.width + cx) * 4;
            if let Some(dst) = self.data.get_mut(at..at + 4) {
                dst.copy_from_slice(&bytes);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BGRX: Masks = Masks::new(0x00ff_0000, 0x0000_ff00, 0x0000_00ff, 0);

    #[test]
    fn packs_truecolor_pixels() {
        assert_eq!(BGRX.pack((0x12, 0x34, 0x56)), 0x0012_3456);
        // A 5-6-5 visual keeps each channel's top bits.
        let rgb565 = Masks::new(0xf800, 0x07e0, 0x001f, 0);
        assert_eq!(rgb565.pack((0xff, 0xff, 0xff)), 0xffff);
        assert_eq!(rgb565.pack((0x08, 0x04, 0x08)), 0x0821);
        // An ARGB visual keeps every pixel opaque.
        let argb = Masks::new(0x00ff_0000, 0x0000_ff00, 0x0000_00ff, 0xff00_0000);
        assert_eq!(argb.pack((0, 0, 0)), 0xff00_0000);
    }

    #[test]
    fn blit_clips_to_the_canvas() {
        let mut c = Canvas::new(2, 2, 0, true);
        let img = image::RgbImage::from_pixel(2, 2, image::Rgb([1, 2, 3]));
        c.blit(&img, 1, -1, &BGRX);
        let px = |x: usize, y: usize| &c.data[(y * 2 + x) * 4..(y * 2 + x) * 4 + 4];
        assert_eq!(px(1, 0), &[3, 2, 1, 0]);
        assert_eq!(px(0, 0), &[0, 0, 0, 0]);
        assert_eq!(px(0, 1), &[0, 0, 0, 0]);
    }
}

// Rust guideline compliant 2026-05-18
