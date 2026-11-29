//! Camera images and the resampling used to feed the models.

/// A borrowed RGB image, 3 bytes per pixel, rows stored top to bottom.
#[derive(Debug, Clone, Copy)]
pub struct Frame<'a> {
    pub width: u32,
    pub height: u32,
    pub data: &'a [u8],
}

/// An RGB image that owns its pixels.
#[derive(Debug, Clone, Default)]
pub struct OwnedFrame {
    pub width: u32,
    pub height: u32,
    pub data: Vec<u8>,
}

impl OwnedFrame {
    pub fn as_frame(&self) -> Frame<'_> {
        Frame {
            width: self.width,
            height: self.height,
            data: &self.data,
        }
    }
}

impl Frame<'_> {
    /// Bilinear sample at a sub-pixel position. Outside the image the
    /// colour is black, like the zero padding MediaPipe uses.
    #[inline]
    fn sample(&self, x: f32, y: f32) -> [f32; 3] {
        // Pixel centres sit at integer + 0.5.
        let x = x - 0.5;
        let y = y - 0.5;
        let x0 = x.floor();
        let y0 = y.floor();
        let fx = x - x0;
        let fy = y - y0;
        let (x0, y0) = (x0 as i64, y0 as i64);

        let mut out = [0.0; 3];
        for (dy, wy) in [(0, 1.0 - fy), (1, fy)] {
            for (dx, wx) in [(0, 1.0 - fx), (1, fx)] {
                let w = wx * wy;
                if w == 0.0 {
                    continue;
                }
                let (px, py) = (x0 + dx, y0 + dy);
                if px < 0 || py < 0 || px >= self.width as i64 || py >= self.height as i64 {
                    continue;
                }
                let i = (py as usize * self.width as usize + px as usize) * 3;
                out[0] += w * self.data[i] as f32;
                out[1] += w * self.data[i + 1] as f32;
                out[2] += w * self.data[i + 2] as f32;
            }
        }
        out
    }
}

/// An oriented square region of a frame, in frame pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Region {
    pub center: [f32; 2],
    /// Side length.
    pub size: f32,
    /// Rotation in radians; positive turns the region clockwise on screen.
    pub angle: f32,
}

impl Region {
    /// Unit vectors of the region's x and y axes, in frame coordinates.
    fn axes(&self) -> ([f32; 2], [f32; 2]) {
        let (s, c) = self.angle.sin_cos();
        ([c, s], [-s, c])
    }

    /// Converts a point given in output pixels (0..`out_size`) to frame pixels.
    pub fn to_frame(self, x: f32, y: f32, out_size: usize) -> [f32; 2] {
        let (ex, ey) = self.axes();
        let k = self.size / out_size as f32;
        let lx = x * k - self.size / 2.0;
        let ly = y * k - self.size / 2.0;
        [
            self.center[0] + lx * ex[0] + ly * ey[0],
            self.center[1] + lx * ex[1] + ly * ey[1],
        ]
    }

    /// Resamples the region into `out` as an `out_size` x `out_size` RGB
    /// tensor (NHWC layout), mapping each byte value `v` to `v * scale + offset`.
    pub fn extract(
        &self,
        frame: &Frame,
        out_size: usize,
        scale: f32,
        offset: f32,
        out: &mut [f32],
    ) {
        debug_assert_eq!(out.len(), out_size * out_size * 3);
        let (ex, ey) = self.axes();
        let k = self.size / out_size as f32;
        // Frame position of the centre of output pixel (0, 0).
        let start = self.to_frame(0.5, 0.5, out_size);
        let mut i = 0;
        for v in 0..out_size {
            let row = [
                start[0] + v as f32 * k * ey[0],
                start[1] + v as f32 * k * ey[1],
            ];
            for u in 0..out_size {
                let px = row[0] + u as f32 * k * ex[0];
                let py = row[1] + u as f32 * k * ex[1];
                let rgb = frame.sample(px, py);
                out[i] = rgb[0] * scale + offset;
                out[i + 1] = rgb[1] * scale + offset;
                out[i + 2] = rgb[2] * scale + offset;
                i += 3;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn gradient(width: u32, height: u32) -> OwnedFrame {
        let mut data = Vec::with_capacity((width * height * 3) as usize);
        for y in 0..height {
            for x in 0..width {
                data.extend_from_slice(&[x as u8, y as u8, 7]);
            }
        }
        OwnedFrame {
            width,
            height,
            data,
        }
    }

    #[test]
    fn axis_aligned_region_copies_pixels() {
        let img = gradient(16, 16);
        let region = Region {
            center: [8.0, 8.0],
            size: 16.0,
            angle: 0.0,
        };
        let mut out = vec![0.0; 16 * 16 * 3];
        region.extract(&img.as_frame(), 16, 1.0, 0.0, &mut out);
        let at = |x: usize, y: usize| &out[(y * 16 + x) * 3..(y * 16 + x) * 3 + 3];
        assert_eq!(at(3, 5), &[3.0, 5.0, 7.0]);
        assert_eq!(at(15, 0), &[15.0, 0.0, 7.0]);
    }

    #[test]
    fn outside_pixels_are_black() {
        let img = gradient(4, 4);
        let region = Region {
            center: [100.0, 100.0],
            size: 4.0,
            angle: 0.0,
        };
        let mut out = vec![1.0; 4 * 4 * 3];
        region.extract(&img.as_frame(), 4, 1.0, -1.0, &mut out);
        assert!(out.iter().all(|&v| v == -1.0));
    }

    #[test]
    fn rotated_region_maps_points_consistently() {
        let region = Region {
            center: [50.0, 40.0],
            size: 20.0,
            angle: std::f32::consts::FRAC_PI_2,
        };
        // Output centre is the region centre whatever the rotation.
        assert_eq!(region.to_frame(8.0, 8.0, 16), [50.0, 40.0]);
        // A quarter turn clockwise: output "right" points down on screen.
        let p = region.to_frame(16.0, 8.0, 16);
        assert!((p[0] - 50.0).abs() < 1e-4 && (p[1] - 50.0).abs() < 1e-4);
    }
}
