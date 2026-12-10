use tray_icon::Icon;

const SIDE: usize = 32;
const INK: [u8; 4] = [17, 23, 35, 255];
const BLUE: [u8; 4] = [60, 175, 230, 255];
const DIGITS: [[u8; 5]; 10] = [
    [7, 5, 5, 5, 7],
    [2, 6, 2, 2, 7],
    [7, 1, 7, 4, 7],
    [7, 1, 7, 1, 7],
    [5, 5, 7, 1, 1],
    [7, 4, 7, 1, 7],
    [7, 4, 7, 5, 7],
    [7, 1, 1, 1, 1],
    [7, 5, 7, 5, 7],
    [7, 5, 7, 1, 7],
];
const PLUS: [u8; 5] = [0, 2, 7, 2, 0];

/// Zero is the plain companion icon. Ten represents every count displayed as 9+.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct Badge(u8);

impl Badge {
    pub(crate) fn for_count(unread: usize) -> Self {
        Self(unread.min(10) as u8)
    }

    pub(crate) fn icon(self) -> anyhow::Result<Icon> {
        Ok(Icon::from_rgba(self.rgba(), SIDE as u32, SIDE as u32)?)
    }

    fn rgba(self) -> Vec<u8> {
        let mut pixels = INK.repeat(SIDE * SIDE);
        for y in 4..28 {
            for x in 4..28 {
                let start = (y * SIDE + x) * 4;
                pixels[start..start + 4].copy_from_slice(&BLUE);
            }
        }
        match self.0 {
            0 => {}
            10 => {
                draw_glyph(&mut pixels, DIGITS[9], 5, 8, 3);
                draw_glyph(&mut pixels, PLUS, 17, 8, 3);
            }
            digit => draw_glyph(&mut pixels, DIGITS[digit as usize], 10, 6, 4),
        }
        pixels
    }
}

fn draw_glyph(pixels: &mut [u8], rows: [u8; 5], left: usize, top: usize, scale: usize) {
    for (row, bits) in rows.into_iter().enumerate() {
        for column in 0..3 {
            if bits & (4 >> column) == 0 {
                continue;
            }
            let x = left + column * scale;
            let y = top + row * scale;
            for dy in 0..scale {
                let start = ((y + dy) * SIDE + x) * 4;
                for pixel in pixels[start..start + scale * 4].chunks_exact_mut(4) {
                    pixel.copy_from_slice(&INK);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn renders_all_single_digits_and_one_overflow_icon() {
        let images: HashSet<_> = (0..=10).map(|n| Badge::for_count(n).rgba()).collect();
        assert_eq!(images.len(), 11);
        assert_eq!(
            Badge::for_count(usize::MAX).rgba(),
            Badge::for_count(10).rgba()
        );
        let plain = Badge::for_count(0).rgba();
        for (i, pixel) in plain.chunks_exact(4).enumerate() {
            let inside = (4..28).contains(&(i % SIDE)) && (4..28).contains(&(i / SIDE));
            assert_eq!(pixel, if inside { BLUE } else { INK });
        }
    }
}
