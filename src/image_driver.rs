//! The image driver of this crate, in Rust alone: what the GD driver of Intervention Image 3 does to an image, on
//! the canvas of [`crate::gd_image`]. The crate `image` reads and writes the files (JPEG, PNG, GIF, WebP); between
//! the two, every operation of the stack is the modifier of Intervention Image carried call for call
//! (`Drivers/Gd/Modifiers`), its decoders (`Drivers/Gd/Decoders`, `intervention/gif`) and its encoders
//! (`Drivers/Gd/Encoders`) with them — so that a size, a position, a transparency and a pixel come out as the PHP
//! was measured to give them.
//!
//! Where it leaves the PHP: a WebP is always written without loss, `bmp`, `avif`, `tiff` and `tif` are not written,
//! a GIF takes the palette of the crate `image` and not the one GD computes, and the images of an animated GIF are
//! composed by the crate `image`.

use std::io::Cursor;

use image::codecs::gif::{GifDecoder, GifEncoder, Repeat};
use image::codecs::jpeg::JpegEncoder;
use image::codecs::png::PngEncoder;
use image::codecs::webp::WebPEncoder;
use image::{
    AnimationDecoder, Delay, DynamicImage, ExtendedColorType, Frame, ImageDecoder, ImageEncoder, ImageFormat,
    ImageReader, RgbaImage,
};

use crate::error::FileProviderError;
use crate::gd_image::{ALPHA_MAX, GdImage, alpha_of, blue_of, green_of, red_of, true_color_alpha};
use crate::image_color::Color;
use crate::image_geometry::{Rectangle, rotation_cutout};
use crate::image_processor::{DEFAULT_QUALITY, ImageStack, Processor, format_from_mime_type};

/// The quality libjpeg takes when GD is told none (`-1`).
const JPEG_DEFAULT_QUALITY: u8 = 75;
/// The colour `intervention/gif` fills the canvas of an image with when the image tells no transparent colour.
const GIF_CANVAS_FILLING: i32 = 0x7FFF_00FF;
/// The colour GD gives the pixels of the transparent index of a palette once it is brought to true colours.
const PALETTE_TRANSPARENT_PIXEL: i32 = 0x7F00_0000;
/// The colour type of a PNG with a palette, and where its header tells it.
const PNG_COLOR_TYPE_OFFSET: usize = 25;
const PNG_COLOR_TYPE_PALETTE: u8 = 3;

/// An image of an animation, and how long it is shown.
struct ImageFrame {
    native: GdImage,
    delay: Delay,
}

/// An image as Intervention Image holds it: its frames — one, unless it is an animated GIF — and how many times
/// the animation is played, `0` for ever.
struct Image {
    frames: Vec<ImageFrame>,
    loops: u16,
}

impl Image {
    /// `Image::size()`: the size of the first frame.
    fn size(&self) -> Rectangle {
        Rectangle::new(
            i64::from(self.frames[0].native.width()),
            i64::from(self.frames[0].native.height()),
        )
    }
}

/// `applyProcessors()` once the content is known to be an image the driver reads: decoded, every operation of the
/// stack applied in its order, encoded in the format the stack tells or in the one of the source.
pub(crate) fn render(stack: &ImageStack, contents: &[u8], mime_type: &str) -> Result<Vec<u8>, FileProviderError> {
    let mut image = decode(contents)?;
    let quality = stack.quality.unwrap_or(DEFAULT_QUALITY);

    for processor in &stack.processors {
        apply(&mut image, processor)?;
    }

    match stack
        .format
        .as_deref()
        .unwrap_or_else(|| format_from_mime_type(mime_type))
    {
        "png" => encode_png(&image),
        "gif" => encode_gif(&image),
        format @ ("bmp" | "avif" | "tiff" | "tif") => Err(FileProviderError::unsupported_output_format(format)),
        "webp" => encode_webp(&image, quality),
        _ => encode_jpeg(&image, quality),
    }
}

/// The match of `applyProcessors()`.
fn apply(image: &mut Image, processor: &Processor) -> Result<(), FileProviderError> {
    match processor {
        Processor::Scale { width, height } => scale(image, width.map(i64::from), height.map(i64::from)),
        Processor::Cover { width, height } => cover(image, i64::from(*width), i64::from(*height)),
        Processor::Pad {
            width,
            height,
            background,
        } => contain(image, i64::from(*width), i64::from(*height), background),
        Processor::Watermark {
            image: path,
            position,
            padding,
        } => place(image, path, position, *padding),
        Processor::Crop { width, height, x, y } => match (x, y) {
            (Some(x), Some(y)) => crop(image, i64::from(*width), i64::from(*height), *x, *y),
            (Some(_), None) => Err(FileProviderError::crop_without_offset_y()),
            (None, _) => cover(image, i64::from(*width), i64::from(*height)),
        },
        Processor::Rotate { angle } => rotate(image, *angle),
        Processor::Flip { direction } => {
            for frame in &mut image.frames {
                if direction == "horizontal" {
                    frame.native.flip_horizontal();
                } else {
                    frame.native.flip_vertical();
                }
            }

            Ok(())
        }
        Processor::Grayscale => {
            for frame in &mut image.frames {
                frame.native.gray_scale();
            }

            Ok(())
        }
        Processor::Blur { amount } => {
            for frame in &mut image.frames {
                for _ in 0..*amount {
                    frame.native.gaussian_blur();
                }
            }

            Ok(())
        }
    }
}

/// An `int` of the PHP as GD takes it.
fn int(value: i64) -> i32 {
    value.clamp(i64::from(-i32::MAX), i64::from(i32::MAX)) as i32
}

/// `Cloner::cloneEmpty()`: a canvas of a size, filled with a background; a background more transparent than not is
/// its transparent colour. `imagecreatetruecolor()` refuses a size without a width or a height.
fn clone_empty(width: i64, height: i64, background: Color) -> Result<GdImage, FileProviderError> {
    if width < 1 {
        Err(FileProviderError::value(
            "imagecreatetruecolor(): Argument #1 ($width) must be greater than 0",
        ))
    } else if height < 1 {
        Err(FileProviderError::value(
            "imagecreatetruecolor(): Argument #2 ($height) must be greater than 0",
        ))
    } else if width.saturating_mul(height) > i64::from(i32::MAX) {
        // `overflow2()` of libgd, which gives no canvas past `INT_MAX` pixels.
        Err(FileProviderError::value(
            "product of memory allocation multiplication would exceed INT_MAX, failing operation gracefully",
        ))
    } else {
        let mut clone = GdImage::create_true_color(int(width), int(height));

        clone.fill(background.to_native());
        if background.alpha < 128 {
            clone.transparent = background.to_native();
        }

        Ok(clone)
    }
}

/// `Cloner::cloneBlended()`: the image laid on a canvas of its size filled with a background; with the transparent
/// white of an empty canvas, `Cloner::clone()`.
fn clone_blended(native: &GdImage, background: Color) -> Result<GdImage, FileProviderError> {
    let mut clone = clone_empty(i64::from(native.width()), i64::from(native.height()), background)?;

    clone.copy(native, 0, 0, 0, 0, native.width(), native.height());

    Ok(clone)
}

/// `ScaleModifier`: every frame resampled to the size the image scales to.
fn scale(image: &mut Image, width: Option<i64>, height: Option<i64>) -> Result<(), FileProviderError> {
    let size = image.size().scale(width, height)?;

    for frame in &mut image.frames {
        let mut modified = clone_empty(size.width, size.height, Color::TRANSPARENT_WHITE)?;

        modified.copy_resampled(
            &frame.native,
            int(size.pivot.0),
            int(size.pivot.1),
            0,
            0,
            int(size.width),
            int(size.height),
            frame.native.width(),
            frame.native.height(),
        );
        frame.native = modified;
    }

    Ok(())
}

/// `CoverModifier`: the largest part of the image of the proportions asked, taken at its center, resampled to the
/// size asked.
fn cover(image: &mut Image, width: i64, height: i64) -> Result<(), FileProviderError> {
    let size = image.size();
    let crop = Rectangle::new(width, height)
        .contain(size.width, size.height)?
        .align_pivot_to(&size, "center");
    let resize = crop.resize(width, height)?;

    for frame in &mut image.frames {
        let mut modified = clone_empty(resize.width, resize.height, Color::TRANSPARENT_WHITE)?;

        modified.copy_resampled(
            &frame.native,
            0,
            0,
            int(crop.pivot.0),
            int(crop.pivot.1),
            int(resize.width),
            int(resize.height),
            int(crop.width),
            int(crop.height),
        );
        frame.native = modified;
    }

    Ok(())
}

/// `ContainModifier`: the whole image resampled inside the size asked, at its center, on a background; the place
/// of the image is emptied first, for its transparency to be kept.
fn contain(image: &mut Image, width: i64, height: i64, background: &str) -> Result<(), FileProviderError> {
    let crop = image
        .size()
        .contain(width, height)?
        .align_pivot_to(&Rectangle::new(width, height), "center");
    let background = Color::decode(background)?;
    let transparent = true_color_alpha(255, 255, 255, ALPHA_MAX);
    let (left, top) = (int(crop.pivot.0), int(crop.pivot.1));

    for frame in &mut image.frames {
        let mut modified = clone_empty(width, height, background)?;

        modified.alpha_blending = false;
        modified.transparent = transparent;
        modified.filled_rectangle(
            left,
            top,
            left + int(crop.width) - 1,
            top + int(crop.height) - 1,
            transparent,
        );
        modified.alpha_blending = true;
        modified.copy_resampled(
            &frame.native,
            left,
            top,
            0,
            0,
            int(crop.width),
            int(crop.height),
            frame.native.width(),
            frame.native.height(),
        );
        frame.native = modified;
    }

    Ok(())
}

/// `CropModifier` from the top left corner: a canvas of the size asked, white, the image laid on it from an offset
/// without blending. What the canvas shows past the image is what GD reads there.
fn crop(image: &mut Image, width: i64, height: i64, offset_x: i64, offset_y: i64) -> Result<(), FileProviderError> {
    let original = image.size();

    for frame in &mut image.frames {
        let mut modified = clone_empty(width, height, Color::WHITE)?;
        let mut target_width = width.min(original.width);
        let mut target_height = height.min(original.height);

        if target_width < original.width {
            target_width = target_width.saturating_add(offset_x);
        }
        if target_height < original.height {
            target_height = target_height.saturating_add(offset_y);
        }

        modified.alpha_blending = false;
        modified.copy_resampled(
            &frame.native,
            int(offset_x.saturating_neg()),
            int(offset_y.saturating_neg()),
            0,
            0,
            int(target_width),
            int(target_height),
            int(target_width),
            int(target_height),
        );
        frame.native = modified;
    }

    Ok(())
}

/// `RotateModifier`: every frame turned counter-clockwise against a transparent background, then laid on a white
/// canvas where the place of the turned image has been cut out.
fn rotate(image: &mut Image, angle: f64) -> Result<(), FileProviderError> {
    let rotation_angle = angle % 360.0;

    for frame in &mut image.frames {
        let transparent = match frame.native.transparent {
            -1 => true_color_alpha(255, 255, 255, ALPHA_MAX),
            transparent => transparent,
        };
        let rotated = frame.native.rotate_interpolated(rotation_angle as f32, transparent);
        let mut container = Rectangle::new(i64::from(rotated.width()), i64::from(rotated.height()));

        container.move_pivot("center", 0, 0);

        let cutout = rotation_cutout(
            i64::from(frame.native.width()),
            i64::from(frame.native.height()),
            &container,
            -rotation_angle,
        );
        let mut modified = clone_empty(container.width, container.height, Color::WHITE)?;

        modified.alpha_blending = false;
        modified.filled_polygon(&cutout, modified.transparent);
        modified.alpha_blending = true;
        modified.copy(&rotated, 0, 0, 0, 0, rotated.width(), rotated.height());
        frame.native = modified;
    }

    Ok(())
}

/// `PlaceModifier`: an image read from a local path laid on every frame, at a named position, `padding` pixels
/// away from the edges the position names.
fn place(image: &mut Image, path: &str, position: &str, padding: i64) -> Result<(), FileProviderError> {
    let contents = std::fs::read(path).map_err(|_| FileProviderError::unable_to_decode_input())?;
    let watermark = decode(&contents)?;
    let mut size = image.size();
    let mut watermark_size = watermark.size();

    size.move_pivot(position, padding, padding);
    watermark_size.move_pivot(position, 0, 0);

    let (left, top) = size.relative_position_to(&watermark_size);
    let native = &watermark.frames[0].native;

    for frame in &mut image.frames {
        frame.native.alpha_blending = true;
        frame
            .native
            .copy(native, int(left), int(top), 0, 0, native.width(), native.height());
    }

    Ok(())
}

/// `AlignRotationModifier`: a JPEG turned the way its EXIF orientation tells.
fn align_rotation(image: &mut Image, orientation: u8) -> Result<(), FileProviderError> {
    let (angle, is_flopped) = match orientation {
        2 => (0.0, true),
        3 => (180.0, false),
        4 => (180.0, true),
        5 => (270.0, true),
        6 => (270.0, false),
        7 => (90.0, true),
        8 => (90.0, false),
        _ => (0.0, false),
    };

    if angle != 0.0 {
        rotate(image, angle)?;
    }
    if is_flopped == true {
        for frame in &mut image.frames {
            frame.native.flip_horizontal();
        }
    }

    Ok(())
}

/// `BinaryImageDecoder::decode()`: the image a content holds, whatever MIME type it was told with.
fn decode(contents: &[u8]) -> Result<Image, FileProviderError> {
    match image::guess_format(contents) {
        Ok(ImageFormat::Gif) => decode_gif(contents),
        Ok(format @ (ImageFormat::Jpeg | ImageFormat::Png | ImageFormat::WebP)) => decode_still(contents, format),
        _ => Err(FileProviderError::unable_to_decode_input()),
    }
}

/// `decodeBinary()`: one frame in true colours, its alpha brought to the 7 bits of GD. GD reads a PNG with a
/// palette as a palette, and an image brought from a palette to true colours no longer blends.
fn decode_still(contents: &[u8], format: ImageFormat) -> Result<Image, FileProviderError> {
    let mut decoder = ImageReader::with_format(Cursor::new(contents), format)
        .into_decoder()
        .map_err(|_| FileProviderError::unable_to_decode_input())?;
    let orientation = decoder
        .orientation()
        .map(|orientation| orientation.to_exif())
        .unwrap_or(1);
    let decoded = DynamicImage::from_decoder(decoder)
        .map_err(|_| FileProviderError::unable_to_decode_input())?
        .into_rgba8();
    let pixels = decoded
        .pixels()
        .map(|pixel| {
            true_color_alpha(
                i32::from(pixel.0[0]),
                i32::from(pixel.0[1]),
                i32::from(pixel.0[2]),
                ALPHA_MAX - i32::from(pixel.0[3] >> 1),
            )
        })
        .collect();
    let mut native = GdImage::from_pixels(decoded.width() as i32, decoded.height() as i32, pixels);
    let is_palette = format == ImageFormat::Png && contents.get(PNG_COLOR_TYPE_OFFSET) == Some(&PNG_COLOR_TYPE_PALETTE);

    native.alpha_blending = is_palette == false;

    let mut image = Image {
        frames: vec![ImageFrame {
            native,
            delay: Delay::from_numer_denom_ms(0, 1),
        }],
        loops: 0,
    };

    if image.frames[0].native.width() < 1 || image.frames[0].native.height() < 1 {
        Err(FileProviderError::unable_to_decode_input())
    } else {
        if format == ImageFormat::Jpeg {
            align_rotation(&mut image, orientation)?;
        }

        Ok(image)
    }
}

/// `decodeGif()`: the frames of a GIF, each one the whole picture at its time. A GIF of one image is the image GD
/// reads, brought from its palette to true colours; the images of an animation are the canvases
/// `Splitter::coalesceToResources()` builds, filled with the transparent colour the image tells or with a magenta.
fn decode_gif(contents: &[u8]) -> Result<Image, FileProviderError> {
    let frames = GifDecoder::new(Cursor::new(contents))
        .map_err(|_| FileProviderError::unable_to_decode_input())?
        .into_frames()
        .collect_frames()
        .map_err(|_| FileProviderError::unable_to_decode_input())?;
    let blocks = GifBlocks::read(contents);
    let is_animated = frames.len() > 1;
    let mut image = Image {
        frames: Vec::new(),
        loops: blocks.loops,
    };

    for (index, frame) in frames.into_iter().enumerate() {
        let told = blocks.frames.get(index).copied().unwrap_or_default();
        let delay = frame.delay();
        let buffer = frame.into_buffer();
        // The first image of an animation is kept as GD reads it when nothing is to be cleared before it.
        let is_canvas = is_animated == true && (index > 0 || matches!(told.disposal, 1 | 3) == false);
        let filling = told.transparent.unwrap_or(GIF_CANVAS_FILLING);
        let hole = if is_canvas == true {
            filling
        } else {
            PALETTE_TRANSPARENT_PIXEL
        };
        let pixels = buffer
            .pixels()
            .map(|pixel| match pixel.0[3] {
                0 => hole,
                _ => true_color_alpha(i32::from(pixel.0[0]), i32::from(pixel.0[1]), i32::from(pixel.0[2]), 0),
            })
            .collect();
        let mut native = GdImage::from_pixels(buffer.width() as i32, buffer.height() as i32, pixels);

        native.alpha_blending = is_animated;
        native.transparent = if is_canvas == true {
            filling
        } else {
            told.transparent.unwrap_or(-1)
        };
        image.frames.push(ImageFrame { native, delay });
    }

    if image.frames.is_empty() == true || image.frames[0].native.width() < 1 || image.frames[0].native.height() < 1 {
        Err(FileProviderError::unable_to_decode_input())
    } else {
        Ok(image)
    }
}

/// What the blocks of an image of a GIF tell and its decoder keeps for itself.
#[derive(Debug, Clone, Copy, Default)]
struct GifFrameBlocks {
    /// The disposal method of its graphic control extension, `0` without one.
    disposal: u8,
    /// The colour of its transparent index as GD holds it, fully transparent.
    transparent: Option<i32>,
}

/// What the blocks of a GIF tell and its decoder keeps for itself.
#[derive(Debug, Default)]
struct GifBlocks {
    /// How many times the animation is played — the NETSCAPE2.0 extension; `0` for ever, and without one.
    loops: u16,
    frames: Vec<GifFrameBlocks>,
}

impl GifBlocks {
    /// The blocks walked from the header to the trailer, the pictures themselves skipped.
    fn read(contents: &[u8]) -> GifBlocks {
        let byte = |position: usize| contents.get(position).copied().unwrap_or_default();
        let table_length = |packed: u8| {
            if packed & 0x80 != 0 {
                3_usize << ((packed & 0x07) + 1)
            } else {
                0
            }
        };
        let global_table = 13;
        let global_length = table_length(byte(10));
        let mut blocks = GifBlocks::default();
        let mut position = global_table + global_length;
        let mut control: Option<(u8, Option<u8>)> = None;
        let mut is_read = false;

        while is_read == false {
            match byte(position) {
                // An extension: graphic control, application, or another one.
                0x21 => {
                    let label = byte(position + 1);

                    position += 2;
                    if label == 0xF9 {
                        let packed = byte(position + 1);
                        let transparent = if packed & 0x01 != 0 {
                            Some(byte(position + 4))
                        } else {
                            None
                        };

                        control = Some(((packed >> 2) & 0x07, transparent));
                    } else if label == 0xFF
                        && contents.get(position + 1..position + 12) == Some(b"NETSCAPE2.0".as_slice())
                        && byte(position + 12) == 3
                        && byte(position + 13) == 1
                    {
                        blocks.loops = u16::from_le_bytes([byte(position + 14), byte(position + 15)]);
                    }
                    position = GifBlocks::skip_sub_blocks(contents, position);
                }
                // An image: its descriptor, its colour table when it has one, its picture.
                0x2C => {
                    let local_length = table_length(byte(position + 9));
                    let (table, length) = if local_length > 0 {
                        (position + 10, local_length)
                    } else {
                        (global_table, global_length)
                    };
                    let (disposal, index) = control.take().unwrap_or_default();
                    let transparent = index
                        .map(usize::from)
                        .filter(|index| index * 3 + 2 < length)
                        .map(|index| {
                            true_color_alpha(
                                i32::from(byte(table + index * 3)),
                                i32::from(byte(table + index * 3 + 1)),
                                i32::from(byte(table + index * 3 + 2)),
                                ALPHA_MAX,
                            )
                        });

                    blocks.frames.push(GifFrameBlocks { disposal, transparent });
                    position = GifBlocks::skip_sub_blocks(contents, position + 10 + local_length + 1);
                }
                _ => is_read = true,
            }
        }

        blocks
    }

    /// The position after a run of sub-blocks and its terminator.
    fn skip_sub_blocks(contents: &[u8], start: usize) -> usize {
        let mut position = start;

        while let Some(size) = contents.get(position).copied().filter(|size| *size > 0) {
            position += usize::from(size) + 1;
        }

        position + 1
    }
}

/// The alpha of GD on the 8 bits of a file, as `gd_png.c` and `gd_webp.c` write it.
fn alpha_to_file(alpha: i32) -> u8 {
    (255 - ((alpha << 1) + (alpha >> 6))) as u8
}

/// The pixels of a canvas as a file holds them: red, green, blue, alpha.
fn rgba_bytes(native: &GdImage) -> Vec<u8> {
    native
        .pixels()
        .iter()
        .flat_map(|pixel| {
            [
                red_of(*pixel) as u8,
                green_of(*pixel) as u8,
                blue_of(*pixel) as u8,
                alpha_to_file(alpha_of(*pixel)),
            ]
        })
        .collect()
}

fn encoder_error(error: image::ImageError) -> FileProviderError {
    FileProviderError::encoder(&error.to_string())
}

/// `PngEncoder`: the first frame cloned on a transparent canvas, written with its alpha.
fn encode_png(image: &Image) -> Result<Vec<u8>, FileProviderError> {
    let native = clone_blended(&image.frames[0].native, Color::TRANSPARENT_WHITE)?;
    let mut encoded = Vec::new();

    PngEncoder::new(&mut encoded)
        .write_image(
            &rgba_bytes(&native),
            native.width() as u32,
            native.height() as u32,
            ExtendedColorType::Rgba8,
        )
        .map_err(encoder_error)?;

    Ok(encoded)
}

/// `JpegEncoder`: the first frame laid on white, written at a quality from 0 to 100, `-1` for the one of libjpeg.
fn encode_jpeg(image: &Image, quality: i64) -> Result<Vec<u8>, FileProviderError> {
    if (-1..=100).contains(&quality) == false {
        Err(FileProviderError::value(
            "imagejpeg(): Argument #3 ($quality) must be at between -1 and 100",
        ))
    } else {
        let native = clone_blended(&image.frames[0].native, Color::WHITE)?;
        let pixels: Vec<u8> = native
            .pixels()
            .iter()
            .flat_map(|pixel| [red_of(*pixel) as u8, green_of(*pixel) as u8, blue_of(*pixel) as u8])
            .collect();
        // libjpeg reads a quality of 0 as 1.
        let quality = match quality {
            -1 => JPEG_DEFAULT_QUALITY,
            0 => 1,
            quality => quality as u8,
        };
        let mut encoded = Vec::new();

        JpegEncoder::new_with_quality(&mut encoded, quality)
            .write_image(
                &pixels,
                native.width() as u32,
                native.height() as u32,
                ExtendedColorType::Rgb8,
            )
            .map_err(encoder_error)?;

        Ok(encoded)
    }
}

/// `WebpEncoder`: the first frame as it is, without loss whatever the quality — the crate `image` writes no other
/// WebP; GD refuses a quality below `-1`.
fn encode_webp(image: &Image, quality: i64) -> Result<Vec<u8>, FileProviderError> {
    if quality < -1 {
        Err(FileProviderError::value(
            "imagewebp(): Argument #3 ($quality) must be greater than or equal to -1",
        ))
    } else {
        let native = &image.frames[0].native;
        let mut encoded = Vec::new();

        WebPEncoder::new_lossless(&mut encoded)
            .write_image(
                &rgba_bytes(native),
                native.width() as u32,
                native.height() as u32,
                ExtendedColorType::Rgba8,
            )
            .map_err(encoder_error)?;

        Ok(encoded)
    }
}

/// `GifEncoder`: every frame cloned on a transparent canvas; a pixel of the transparent colour of the clone is
/// transparent, any other one opaque — GD writes no other transparency in a GIF. An animation keeps its delays and
/// tells how many times it is played.
fn encode_gif(image: &Image) -> Result<Vec<u8>, FileProviderError> {
    let mut frames = Vec::new();
    let mut encoded = Vec::new();

    for frame in &image.frames {
        let native = clone_blended(&frame.native, Color::TRANSPARENT_WHITE)?;
        let pixels: Vec<u8> = native
            .pixels()
            .iter()
            .flat_map(|pixel| {
                if *pixel == native.transparent {
                    [0, 0, 0, 0]
                } else {
                    [red_of(*pixel) as u8, green_of(*pixel) as u8, blue_of(*pixel) as u8, 255]
                }
            })
            .collect();
        let buffer = RgbaImage::from_raw(native.width() as u32, native.height() as u32, pixels)
            .ok_or_else(|| FileProviderError::encoder("Unable to encode the frame"))?;

        frames.push(Frame::from_parts(buffer, 0, 0, frame.delay));
    }

    {
        let mut encoder = GifEncoder::new(&mut encoded);

        if image.frames.len() > 1 {
            encoder
                .set_repeat(match image.loops {
                    0 => Repeat::Infinite,
                    loops => Repeat::Finite(loops),
                })
                .map_err(encoder_error)?;
        }
        encoder.encode_frames(frames).map_err(encoder_error)?;
    }

    Ok(encoded)
}
