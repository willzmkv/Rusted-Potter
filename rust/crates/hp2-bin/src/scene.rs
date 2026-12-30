//! The last place played, kept as a picture beside the saves for the title screen's background.

use hp2_ui::ColorImage;
use std::io::Write;
use std::path::PathBuf;

/// The folder `src/kernel/kernel_path.c` keeps the saves in.
fn path() -> Option<PathBuf> {
    let data = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .or_else(|| Some(PathBuf::from(std::env::var_os("HOME")?).join(".local/share")))?;
    Some(data.join("xboxrecomp/hp2_last_scene.ppm"))
}

/// Shrink a frame to about 1280 wide by whole steps, as RGB.
fn shrink(w: usize, h: usize, rgba: &[u8]) -> (usize, usize, Vec<u8>) {
    let n = (w / 1280).max(1);
    let (ow, oh) = (w / n, h / n);
    let mut out = Vec::with_capacity(ow * oh * 3);
    for y in 0..oh {
        for x in 0..ow {
            let mut sum = [0u32; 3];
            for dy in 0..n {
                for dx in 0..n {
                    let at = ((y * n + dy) * w + x * n + dx) * 4;
                    for (s, v) in sum.iter_mut().zip(&rgba[at..at + 3]) {
                        *s += *v as u32;
                    }
                }
            }
            out.extend(sum.map(|s| (s / (n * n) as u32) as u8));
        }
    }
    (ow, oh, out)
}

/// Keep a frame seen at `aspect`; returns it as shown. A frame that is nearly black is not worth keeping.
pub fn keep(w: u32, h: u32, rgba: &[u8], aspect: f32) -> Option<ColorImage> {
    let (w, h, rgb) = shrink(w as usize, h as usize, rgba);
    let mean = rgb.iter().map(|&v| v as u64).sum::<u64>() / rgb.len().max(1) as u64;
    if mean < 8 {
        return None;
    }
    if let Some(path) = path() {
        let write = || -> std::io::Result<()> {
            std::fs::create_dir_all(path.parent().unwrap())?;
            let part = path.with_extension("part");
            let mut f = std::fs::File::create(&part)?;
            write!(f, "P6\n# {aspect}\n{w} {h}\n255\n")?;
            f.write_all(&rgb)?;
            std::fs::rename(part, &path)
        };
        if let Err(e) = write() {
            log::warn!("[MENU] scene not kept at {}: {e}", path.display());
        }
    }
    Some(ColorImage::from_rgb([w, h], &rgb))
}

fn parse(ppm: &[u8]) -> Option<(ColorImage, f32)> {
    let mut parts = ppm.splitn(5, |b| *b == b'\n').map(|l| (l, std::str::from_utf8(l).unwrap_or("")));
    if parts.next()?.1 != "P6" {
        return None;
    }
    let aspect: f32 = parts.next()?.1.strip_prefix("# ")?.parse().ok()?;
    let (w, h) = parts.next()?.1.split_once(' ')?;
    let (w, h): (usize, usize) = (w.parse().ok()?, h.parse().ok()?);
    parts.next()?;
    let rgb = parts.next()?.0;
    let sane = (1..=4096).contains(&w) && (1..=4096).contains(&h) && (1.0..=4.0).contains(&aspect);
    (sane && rgb.len() == w * h * 3).then(|| (ColorImage::from_rgb([w, h], rgb), aspect))
}

pub fn last() -> Option<(ColorImage, f32)> {
    parse(&std::fs::read(path()?).ok()?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frames_shrink_by_whole_steps_and_damaged_files_are_refused() {
        let rgba: Vec<u8> = (0..2560 * 4).flat_map(|i| [if i % 2 == 0 { 100 } else { 200 }, 0, 50, 255]).collect();
        let (w, h, rgb) = shrink(2560, 4, &rgba);
        assert_eq!((w, h, &rgb[..3]), (1280, 2, &[150, 0, 50][..]));
        let mut ppm = b"P6\n# 1.5\n2 1\n255\n".to_vec();
        ppm.extend([10, 10, 10, 1, 2, 3]); // 10 is a line feed: pixels must not be split at it
        let (image, aspect) = parse(&ppm).unwrap();
        assert_eq!((image.size, aspect), ([2, 1], 1.5));
        ppm.pop();
        assert!(parse(&ppm).is_none());
    }
}
