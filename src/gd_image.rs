//! A canvas as GD holds it, and the operations of libgd the image stack draws with. The PHP renders its images with
//! the GD driver of Intervention Image; here the same functions of libgd 2.3.3 are carried line for line (`gd.c`,
//! `gd_interpolation.c`, `gd_filter.c`, `gd_rotate.c`, `gd_transform.c`), so that a pixel comes out as GD computes
//! it: a colour on 32 bits with 7 bits of alpha (0 opaque, 127 transparent), a blending flag, a transparent colour.
//! The arithmetic keeps the types of the C: `f32` where libgd computes in `float`, `f64` in `double`, integers
//! truncated where it casts.

/// `gdAlphaMax`.
pub(crate) const ALPHA_MAX: i32 = 127;
/// `gdAlphaOpaque`.
pub(crate) const ALPHA_OPAQUE: i32 = 0;
/// `gdAlphaTransparent`.
pub(crate) const ALPHA_TRANSPARENT: i32 = 127;
/// The weights of `IMG_FILTER_GAUSSIAN_BLUR`, and what they are divided by.
const GAUSSIAN_FILTER: [[f32; 3]; 3] = [[1.0, 2.0, 1.0], [2.0, 4.0, 2.0], [1.0, 2.0, 1.0]];
const GAUSSIAN_FILTER_DIVISOR: f32 = 16.0;

/// `gdTrueColorAlpha()`.
pub(crate) fn true_color_alpha(red: i32, green: i32, blue: i32, alpha: i32) -> i32 {
    (alpha << 24) + (red << 16) + (green << 8) + blue
}

/// `gdTrueColorGetAlpha()`.
pub(crate) fn alpha_of(color: i32) -> i32 {
    (color & 0x7F00_0000) >> 24
}

/// `gdTrueColorGetRed()`.
pub(crate) fn red_of(color: i32) -> i32 {
    (color & 0x00FF_0000) >> 16
}

/// `gdTrueColorGetGreen()`.
pub(crate) fn green_of(color: i32) -> i32 {
    (color & 0x0000_FF00) >> 8
}

/// `gdTrueColorGetBlue()`.
pub(crate) fn blue_of(color: i32) -> i32 {
    color & 0x0000_00FF
}

/// `gdAlphaBlend()`: a colour laid over another one.
pub(crate) fn alpha_blend(destination: i32, source: i32) -> i32 {
    let source_alpha = alpha_of(source);
    let destination_alpha = alpha_of(destination);

    if source_alpha == ALPHA_OPAQUE {
        source
    } else if source_alpha == ALPHA_TRANSPARENT {
        destination
    } else if destination_alpha == ALPHA_TRANSPARENT {
        source
    } else {
        let source_weight = ALPHA_TRANSPARENT - source_alpha;
        let destination_weight = (ALPHA_TRANSPARENT - destination_alpha) * source_alpha / ALPHA_MAX;
        let total_weight = source_weight + destination_weight;
        let alpha = source_alpha * destination_alpha / ALPHA_MAX;
        let red = (red_of(source) * source_weight + red_of(destination) * destination_weight) / total_weight;
        let green = (green_of(source) * source_weight + green_of(destination) * destination_weight) / total_weight;
        let blue = (blue_of(source) * source_weight + blue_of(destination) * destination_weight) / total_weight;

        (alpha << 24) + (red << 16) + (green << 8) + blue
    }
}

/// `filter_linear()`: the weight of a pixel at a distance, the interpolation of a rotation.
fn filter_linear(distance: f64) -> f64 {
    let distance = distance.abs();

    if distance < 1.0 { 1.0 - distance } else { 0.0 }
}

/// A true colour image of GD (`gdImage`).
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct GdImage {
    width: i32,
    height: i32,
    /// `tpixels`, row after row.
    pixels: Vec<i32>,
    /// `alphaBlendingFlag`: a pixel is laid over the one it replaces when set, written as it is otherwise.
    pub(crate) alpha_blending: bool,
    /// `transparent`: the colour a copy leaves out, `-1` for none.
    pub(crate) transparent: i32,
}

impl GdImage {
    /// `gdImageCreateTrueColor()`: opaque black, blending on, no transparent colour.
    pub(crate) fn create_true_color(width: i32, height: i32) -> GdImage {
        GdImage {
            width,
            height,
            pixels: vec![0; (width.max(0) as usize) * (height.max(0) as usize)],
            alpha_blending: true,
            transparent: -1,
        }
    }

    pub(crate) fn width(&self) -> i32 {
        self.width
    }

    pub(crate) fn height(&self) -> i32 {
        self.height
    }

    /// `gdImageBoundsSafe()`.
    fn is_inside(&self, x: i32, y: i32) -> bool {
        x >= 0 && y >= 0 && x < self.width && y < self.height
    }

    fn offset(&self, x: i32, y: i32) -> usize {
        (y as usize) * (self.width as usize) + (x as usize)
    }

    /// `gdImageGetTrueColorPixel()`: opaque black outside of the image.
    pub(crate) fn get_pixel(&self, x: i32, y: i32) -> i32 {
        if self.is_inside(x, y) == true {
            self.pixels[self.offset(x, y)]
        } else {
            0
        }
    }

    /// `gdImageSetPixel()`: nothing outside of the image; blended or written as the flag tells.
    pub(crate) fn set_pixel(&mut self, x: i32, y: i32, color: i32) {
        if self.is_inside(x, y) == true {
            let offset = self.offset(x, y);

            self.pixels[offset] = if self.alpha_blending == true {
                alpha_blend(self.pixels[offset], color)
            } else {
                color
            };
        }
    }

    /// `gdImageFill()` from the corner of a canvas of one colour: every pixel takes the colour, without blending.
    pub(crate) fn fill(&mut self, color: i32) {
        self.pixels.fill(color);
    }

    /// `gdImageFilledRectangle()`, both corners included.
    pub(crate) fn filled_rectangle(&mut self, x1: i32, y1: i32, x2: i32, y2: i32, color: i32) {
        let left = x1.min(x2).max(0);
        let right = x1.max(x2).min(self.width - 1);
        let top = y1.min(y2).max(0);
        let bottom = y1.max(y2).min(self.height - 1);

        for x in left..=right {
            for y in top..=bottom {
                self.set_pixel(x, y, color);
            }
        }
    }

    /// `gdImageCopy()`: a part of an image laid on this one; a pixel of the transparent colour of the source is
    /// left out.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn copy(
        &mut self,
        source: &GdImage,
        destination_x: i32,
        destination_y: i32,
        source_x: i32,
        source_y: i32,
        width: i32,
        height: i32,
    ) {
        for y in 0..height {
            for x in 0..width {
                let color = source.get_pixel(source_x.saturating_add(x), source_y.saturating_add(y));

                if color != source.transparent {
                    self.set_pixel(destination_x.saturating_add(x), destination_y.saturating_add(y), color);
                }
            }
        }
    }

    /// `gdImageCopyResampled()`: a part of an image stretched over a part of this one, every pixel the weighted
    /// mean of the pixels it covers.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn copy_resampled(
        &mut self,
        source: &GdImage,
        destination_x: i32,
        destination_y: i32,
        source_x: i32,
        source_y: i32,
        destination_width: i32,
        destination_height: i32,
        source_width: i32,
        source_height: i32,
    ) {
        // libgd walks the whole destination and `gdImageSetPixel()` drops what falls outside of the image: only the
        // part inside of it is walked here.
        let last_y = (i64::from(destination_y) + i64::from(destination_height)).min(i64::from(self.height)) as i32;
        let last_x = (i64::from(destination_x) + i64::from(destination_width)).min(i64::from(self.width)) as i32;

        for y in destination_y.max(0)..last_y {
            let row = i64::from(y) - i64::from(destination_y);

            for x in destination_x.max(0)..last_x {
                let column = i64::from(x) - i64::from(destination_x);
                let mut spixels: f32 = 0.0;
                let mut red: f32 = 0.0;
                let mut green: f32 = 0.0;
                let mut blue: f32 = 0.0;
                let mut alpha: f32 = 0.0;
                let mut alpha_sum: f32 = 0.0;
                let mut contribution_sum: f32 = 0.0;
                let sy1 = (row as f32) * (source_height as f32) / (destination_height as f32);
                let sy2 = ((row + 1) as f32) * (source_height as f32) / (destination_height as f32);
                let mut sy = sy1;

                loop {
                    let y_portion: f32;

                    if sy.floor() == sy1.floor() {
                        let mut portion = 1.0 - (sy - sy.floor());

                        if portion > sy2 - sy1 {
                            portion = sy2 - sy1;
                        }
                        y_portion = portion;
                        sy = sy.floor();
                    } else if sy == sy2.floor() {
                        y_portion = sy2 - sy2.floor();
                    } else {
                        y_portion = 1.0;
                    }

                    let sx1 = (column as f32) * (source_width as f32) / (destination_width as f32);
                    let sx2 = ((column + 1) as f32) * (source_width as f32) / (destination_width as f32);
                    let mut sx = sx1;

                    loop {
                        let x_portion: f32;

                        if sx.floor() == sx1.floor() {
                            let mut portion = 1.0 - (sx - sx.floor());

                            if portion > sx2 - sx1 {
                                portion = sx2 - sx1;
                            }
                            x_portion = portion;
                            sx = sx.floor();
                        } else if sx == sx2.floor() {
                            x_portion = sx2 - sx2.floor();
                        } else {
                            x_portion = 1.0;
                        }

                        let contribution = x_portion * y_portion;
                        let pixel = source.get_pixel(
                            (sx as i32).saturating_add(source_x),
                            (sy as i32).saturating_add(source_y),
                        );
                        let alpha_factor = ((ALPHA_MAX - alpha_of(pixel)) as f32) * contribution;

                        red += (red_of(pixel) as f32) * alpha_factor;
                        green += (green_of(pixel) as f32) * alpha_factor;
                        blue += (blue_of(pixel) as f32) * alpha_factor;
                        alpha += (alpha_of(pixel) as f32) * contribution;
                        alpha_sum += alpha_factor;
                        contribution_sum += contribution;
                        spixels += x_portion * y_portion;
                        // Past 2^24 a `float` no longer steps by one: libgd would walk there forever.
                        if sx + 1.0 == sx {
                            break;
                        }
                        sx += 1.0;

                        if (sx < sx2) == false {
                            break;
                        }
                    }

                    if sy + 1.0 == sy {
                        break;
                    }
                    sy += 1.0;

                    if (sy < sy2) == false {
                        break;
                    }
                }

                if spixels != 0.0 {
                    red /= spixels;
                    green /= spixels;
                    blue /= spixels;
                    alpha /= spixels;
                }
                if alpha_sum != 0.0 {
                    if contribution_sum != 0.0 {
                        alpha_sum /= contribution_sum;
                    }
                    red /= alpha_sum;
                    green /= alpha_sum;
                    blue /= alpha_sum;
                }
                // Round up closest next channel value and clamp to max channel value.
                red = if red >= 255.5 { 255.0 } else { red + 0.5 };
                blue = if blue >= 255.5 { 255.0 } else { blue + 0.5 };
                green = if green >= 255.5 { 255.0 } else { green + 0.5 };
                alpha = if alpha >= (ALPHA_MAX as f32) + 0.5 {
                    ALPHA_MAX as f32
                } else {
                    alpha + 0.5
                };

                self.set_pixel(
                    x,
                    y,
                    true_color_alpha(red as i32, green as i32, blue as i32, alpha as i32),
                );
            }
        }
    }

    /// `gdImageFilledPolygon()`: the points are `(x, y)`; every line of the polygon is drawn from an edge to the
    /// next one, both included.
    pub(crate) fn filled_polygon(&mut self, points: &[(i32, i32)], color: i32) {
        if points.is_empty() == false {
            let lowest = points.iter().map(|point| point.1).min().unwrap_or_default();
            let highest = points.iter().map(|point| point.1).max().unwrap_or_default();

            if points.len() > 1 && lowest == highest {
                // Necessary special case: horizontal line.
                let mut x1 = points[0].0;
                let mut x2 = points[0].0;

                for point in &points[1..] {
                    if point.0 < x1 {
                        x1 = point.0;
                    } else if point.0 > x2 {
                        x2 = point.0;
                    }
                }
                self.horizontal_line(lowest, x1, x2, color);
            } else {
                let first = lowest.max(0);
                let last = highest.min(self.height - 1);

                for y in first..=last {
                    let mut crossings: Vec<i32> = Vec::new();

                    for index in 0..points.len() {
                        let previous = if index == 0 { points.len() - 1 } else { index - 1 };
                        let (mut x1, mut y1) = points[previous];
                        let (mut x2, mut y2) = points[index];

                        if y1 == y2 {
                            continue;
                        }
                        if y1 > y2 {
                            (x1, y1, x2, y2) = (x2, y2, x1, y1);
                        }

                        // The math goes through `float`, rounded, as libgd does it.
                        if y >= y1 && y < y2 {
                            let crossing =
                                (((y - y1) * (x2 - x1)) as f32 / ((y2 - y1) as f32)) as f64 + 0.5 + f64::from(x1);

                            crossings.push(crossing as i32);
                        } else if y == highest && y == y2 {
                            crossings.push(x2);
                        }
                    }

                    crossings.sort();
                    for [x1, x2] in crossings.as_chunks::<2>().0 {
                        self.horizontal_line(y, *x1, *x2, color);
                    }
                }
            }
        }
    }

    /// `gdImageLine()` on one line: from `x1` to `x2`, both included.
    fn horizontal_line(&mut self, y: i32, x1: i32, x2: i32, color: i32) {
        for x in x1.min(x2)..=x1.max(x2) {
            self.set_pixel(x, y, color);
        }
    }

    /// `gdImageRotateInterpolated()`: the image turned counter-clockwise, in a new image that holds it whole; the
    /// corners a turn uncovers take `background`. An angle is read to two decimals: a quarter turn moves the pixels
    /// without computing any.
    pub(crate) fn rotate_interpolated(&self, angle: f32, background: i32) -> GdImage {
        let rounded = ((angle * 100.0).floor() as i32) % (360 * 100);

        match rounded {
            0 => self.clone(),
            -27000 | 9000 => self.rotate_90(),
            -18000 | 18000 => self.rotate_180(),
            -9000 | 27000 => self.rotate_270(),
            _ => self.rotate_generic(angle, background),
        }
    }

    /// `gdImageRotate90()`.
    fn rotate_90(&self) -> GdImage {
        let mut rotated = GdImage::create_true_color(self.height, self.width);

        rotated.alpha_blending = false;
        rotated.transparent = self.transparent;
        for y in 0..self.height {
            for x in 0..self.width {
                rotated.set_pixel(y, rotated.height - x - 1, self.get_pixel(x, y));
            }
        }
        rotated.alpha_blending = true;

        rotated
    }

    /// `gdImageRotate180()`.
    fn rotate_180(&self) -> GdImage {
        let mut rotated = GdImage::create_true_color(self.width, self.height);

        rotated.alpha_blending = false;
        rotated.transparent = self.transparent;
        for y in 0..self.height {
            for x in 0..self.width {
                rotated.set_pixel(rotated.width - x - 1, rotated.height - y - 1, self.get_pixel(x, y));
            }
        }
        rotated.alpha_blending = true;

        rotated
    }

    /// `gdImageRotate270()`.
    fn rotate_270(&self) -> GdImage {
        let mut rotated = GdImage::create_true_color(self.height, self.width);

        rotated.alpha_blending = false;
        rotated.transparent = self.transparent;
        for y in 0..self.height {
            for x in 0..self.width {
                rotated.set_pixel(rotated.width - y - 1, x, self.get_pixel(x, y));
            }
        }
        rotated.alpha_blending = true;

        rotated
    }

    /// `gdRotatedImageSize()`: the box that holds the image once turned (`gdAffineRotate()`,
    /// `gdTransformAffineBoundingBox()`).
    fn rotated_size(&self, angle: f32) -> (i32, i32) {
        let sine = (f64::from(angle) * std::f64::consts::PI / 180.0).sin();
        let cosine = (f64::from(angle) * std::f64::consts::PI / 180.0).cos();
        let corners = [
            (0.0, 0.0),
            (f64::from(self.width), 0.0),
            (f64::from(self.width), f64::from(self.height)),
            (0.0, f64::from(self.height)),
        ]
        .map(|(x, y): (f64, f64)| (x * cosine + y * -sine, x * sine + y * cosine));
        let mut lowest = corners[0];
        let mut highest = corners[0];

        for corner in &corners[1..] {
            if lowest.0 > corner.0 {
                lowest.0 = corner.0;
            }
            if lowest.1 > corner.1 {
                lowest.1 = corner.1;
            }
            if highest.0 < corner.0 {
                highest.0 = corner.0;
            }
            if highest.1 < corner.1 {
                highest.1 = corner.1;
            }
        }

        (
            (highest.0 - lowest.0).ceil() as i32,
            (highest.1 - lowest.1).ceil() as i32,
        )
    }

    /// `gdImageRotateGeneric()`: every pixel of the turned image is looked for in the source, in fixed point on 8
    /// bits, and interpolated there.
    fn rotate_generic(&self, degrees: f32, background: i32) -> GdImage {
        let angle: f32 = (-degrees / 180.0) * std::f32::consts::PI;
        let half_height = i64::from(self.height / 2) << 8;
        let half_width = i64::from(self.width / 2) << 8;
        let cosine = (f64::from(-angle).cos() * 256.0) as i64;
        let sine = (f64::from(-angle).sin() * 256.0) as i64;
        let (new_width, new_height) = self.rotated_size(degrees);
        let mut rotated = GdImage::create_true_color(new_width, new_height);

        for i in 0..new_height {
            for j in 0..new_width {
                let fixed_i = i64::from(i - new_height / 2) << 8;
                let fixed_j = i64::from(j - new_width / 2) << 8;
                let fixed_m = ((fixed_j * sine) >> 8) + ((fixed_i * cosine) >> 8) + half_height;
                let fixed_n = ((fixed_j * cosine) >> 8) - ((fixed_i * sine) >> 8) + half_width;
                let m = fixed_m >> 8;
                let n = fixed_n >> 8;
                let offset = rotated.offset(j, i);

                rotated.pixels[offset] =
                    if m < -1 || n < -1 || m >= i64::from(self.height) || n >= i64::from(self.width) {
                        background
                    } else {
                        self.get_pixel_interpolated((fixed_n as f64) / 256.0, (fixed_m as f64) / 256.0, background)
                    };
            }
        }

        rotated
    }

    /// `getPixelOverflowTC()`: the background outside of the image, and in place of its transparent colour.
    fn get_pixel_overflow(&self, x: i32, y: i32, background: i32) -> i32 {
        let mut color = background;

        if self.is_inside(x, y) == true {
            let pixel = self.pixels[self.offset(x, y)];

            if pixel != self.transparent {
                color = pixel;
            } else if background == -1 {
                color = true_color_alpha(0, 0, 0, 127);
            }
        }

        color
    }

    /// `getPixelInterpolated()` with the linear filter, the default one.
    fn get_pixel_interpolated(&self, x: f64, y: f64, background: i32) -> i32 {
        let xi = x as i32;
        let yi = y as i32;
        let mut kernel_x = [0.0_f64; 4];
        let mut kernel_y = [0.0_f64; 4];
        let mut red = 0.0_f64;
        let mut green = 0.0_f64;
        let mut blue = 0.0_f64;
        let mut alpha = 0.0_f64;

        for index in 0..4 {
            kernel_x[index] = filter_linear(f64::from(xi + (index as i32) - 1) - x);
            kernel_y[index] = filter_linear(f64::from(yi + (index as i32) - 1) - y);
        }

        for yii in yi - 1..yi + 3 {
            let kernel_cache_y = kernel_y[(yii - (yi - 1)) as usize];

            for xii in xi - 1..xi + 3 {
                let pixel = self.get_pixel_overflow(xii, yii, background);
                let kernel = kernel_cache_y * kernel_x[(xii - (xi - 1)) as usize];

                red += kernel * f64::from(red_of(pixel));
                green += kernel * f64::from(green_of(pixel));
                blue += kernel * f64::from(blue_of(pixel));
                alpha += kernel * f64::from(alpha_of(pixel));
            }
        }

        true_color_alpha(
            red.clamp(0.0, 255.0) as i32,
            green.clamp(0.0, 255.0) as i32,
            blue.clamp(0.0, 255.0) as i32,
            alpha.clamp(0.0, f64::from(ALPHA_MAX)) as i32,
        )
    }

    /// `gdImageGrayScale()`: every pixel takes its luminance, its alpha kept.
    pub(crate) fn gray_scale(&mut self) {
        for pixel in &mut self.pixels {
            let gray = (0.299 * f64::from(red_of(*pixel))
                + 0.587 * f64::from(green_of(*pixel))
                + 0.114 * f64::from(blue_of(*pixel))) as i32;

            *pixel = true_color_alpha(gray, gray, gray, alpha_of(*pixel));
        }
    }

    /// `gdImageGaussianBlur()`: one pass of the 3 x 3 filter.
    pub(crate) fn gaussian_blur(&mut self) {
        self.convolution(GAUSSIAN_FILTER, GAUSSIAN_FILTER_DIVISOR, 0.0);
    }

    /// `gdImageConvolution()`: every pixel takes the weighted sum of its neighbours, the edges repeated; it is laid
    /// back on the image as the blending flag tells.
    fn convolution(&mut self, filter: [[f32; 3]; 3], divisor: f32, offset: f32) {
        let mut original = GdImage::create_true_color(self.width, self.height);

        original.fill(true_color_alpha(0, 0, 0, 127));
        original.copy(self, 0, 0, 0, 0, self.width, self.height);

        for y in 0..self.height {
            for x in 0..self.width {
                let mut red: f32 = 0.0;
                let mut green: f32 = 0.0;
                let mut blue: f32 = 0.0;
                let alpha = alpha_of(original.get_pixel(x, y));

                for (j, row) in filter.iter().enumerate() {
                    let neighbour_y = (y - 1 + (j as i32)).max(0).min(self.height - 1);

                    for (i, weight) in row.iter().enumerate() {
                        let neighbour_x = (x - 1 + (i as i32)).max(0).min(self.width - 1);
                        let pixel = original.get_pixel(neighbour_x, neighbour_y);

                        red += (red_of(pixel) as f32) * weight;
                        green += (green_of(pixel) as f32) * weight;
                        blue += (blue_of(pixel) as f32) * weight;
                    }
                }

                red = ((red / divisor) + offset).clamp(0.0, 255.0);
                green = ((green / divisor) + offset).clamp(0.0, 255.0);
                blue = ((blue / divisor) + offset).clamp(0.0, 255.0);

                self.set_pixel(x, y, true_color_alpha(red as i32, green as i32, blue as i32, alpha));
            }
        }
    }

    /// `gdImageFlipHorizontal()`: the columns swapped.
    pub(crate) fn flip_horizontal(&mut self) {
        let width = self.width as usize;

        if width > 0 {
            for row in self.pixels.chunks_exact_mut(width) {
                row.reverse();
            }
        }
    }

    /// `gdImageFlipVertical()`: the rows swapped.
    pub(crate) fn flip_vertical(&mut self) {
        let width = self.width as usize;
        let height = self.height as usize;

        for y in 0..height / 2 {
            for x in 0..width {
                self.pixels.swap(y * width + x, (height - 1 - y) * width + x);
            }
        }
    }

    /// The pixels, row after row.
    pub(crate) fn pixels(&self) -> &[i32] {
        &self.pixels
    }

    /// An image of these pixels, row after row.
    pub(crate) fn from_pixels(width: i32, height: i32, pixels: Vec<i32>) -> GdImage {
        GdImage {
            width,
            height,
            pixels,
            alpha_blending: true,
            transparent: -1,
        }
    }
}
