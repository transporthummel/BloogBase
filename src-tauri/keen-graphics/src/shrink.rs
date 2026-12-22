//! Pictures made smaller, for thumbnails.

/// An RGB picture made to fit `most`, each pixel the average of those it
/// stands for. One that fits stays as it is.
pub fn shrink(
    width: usize,
    height: usize,
    rgb: &[u8],
    most: (usize, usize),
) -> (usize, usize, Vec<u8>) {
    if width <= most.0 && height <= most.1 {
        return (width, height, rgb.to_vec());
    }
    let (w, h) = if width * most.1 > height * most.0 {
        (most.0, (height * most.0 / width).max(1))
    } else {
        ((width * most.1 / height).max(1), most.1)
    };
    let mut out = Vec::with_capacity(w * h * 3);
    for y in 0..h {
        let rows = y * height / h..(y + 1) * height / h;
        for x in 0..w {
            let columns = x * width / w..(x + 1) * width / w;
            let mut sum = [0usize; 3];
            for row in rows.clone() {
                let line = &rgb[(row * width + columns.start) * 3..(row * width + columns.end) * 3];
                for pixel in line.as_chunks::<3>().0 {
                    for (sum, &c) in sum.iter_mut().zip(pixel) {
                        *sum += usize::from(c);
                    }
                }
            }
            let count = rows.len() * columns.len();
            out.extend(sum.map(|s| (s / count) as u8));
        }
    }
    (w, h, out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_thumbnail_averages_what_it_leaves_out() {
        // Black and white columns, then a red half.
        let row = [[0; 3], [254; 3], [200, 0, 0], [200, 0, 0]].concat();
        let rgb = row.repeat(2);
        let small = shrink(4, 2, &rgb, (2, 2));
        assert_eq!(small, (2, 1, vec![127, 127, 127, 200, 0, 0]));
        // High ones are as high as they may be.
        let (w, h, _) = shrink(2, 4, &rgb, (2, 2));
        assert_eq!((w, h), (1, 2));
        // Never enlarged, and never without a pixel.
        assert_eq!(shrink(4, 2, &rgb, (9, 9)), (4, 2, rgb.clone()));
        assert_eq!(shrink(8, 1, &rgb, (2, 2)).1, 1);
    }
}
