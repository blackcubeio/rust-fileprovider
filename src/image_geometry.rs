//! The sizes and the positions of the image stack — `Geometry/Rectangle.php`, `Geometry/Polygon.php` and
//! `Geometry/Tools/RectangleResizer.php` of Intervention Image 3: what a size becomes when it is scaled, contained
//! or resized, where a named position lies in it, and the rectangle a rotation cuts out. The rounding is the one of
//! the PHP: `round()` away from zero, `intval()` towards zero.

use crate::error::FileProviderError;

/// `intval(round($value / 2))`.
fn half(value: i64) -> i64 {
    ((value as f64) / 2.0).round() as i64
}

/// A width and a height, and the point they are placed from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Rectangle {
    pub(crate) width: i64,
    pub(crate) height: i64,
    pub(crate) pivot: (i64, i64),
}

impl Rectangle {
    pub(crate) fn new(width: i64, height: i64) -> Rectangle {
        Rectangle {
            width,
            height,
            pivot: (0, 0),
        }
    }

    /// `aspectRatio()`: the PHP divides, and raises when the height is zero.
    fn aspect_ratio(&self) -> Result<f64, FileProviderError> {
        if self.height == 0 {
            Err(FileProviderError::division_by_zero())
        } else {
            Ok((self.width as f64) / (self.height as f64))
        }
    }

    /// `fitsInto()`.
    fn fits_into(&self, width: i64, height: i64) -> bool {
        self.width <= width && self.height <= height
    }

    /// `movePivot()`: the point a named position tells in the rectangle, moved by an offset — towards the inside
    /// from an edge. A position that is not known is the top left corner.
    pub(crate) fn move_pivot(&mut self, position: &str, offset_x: i64, offset_y: i64) {
        self.pivot = match position.to_lowercase().as_str() {
            "top" | "top-center" | "top-middle" | "center-top" | "middle-top" => {
                (half(self.width) + offset_x, offset_y)
            }
            "top-right" | "right-top" => (self.width - offset_x, offset_y),
            "left" | "left-center" | "left-middle" | "center-left" | "middle-left" => {
                (offset_x, half(self.height) + offset_y)
            }
            "right" | "right-center" | "right-middle" | "center-right" | "middle-right" => {
                (self.width - offset_x, half(self.height) + offset_y)
            }
            "bottom-left" | "left-bottom" => (offset_x, self.height - offset_y),
            "bottom" | "bottom-center" | "bottom-middle" | "center-bottom" | "middle-bottom" => {
                (half(self.width) + offset_x, self.height - offset_y)
            }
            "bottom-right" | "right-bottom" => (self.width - offset_x, self.height - offset_y),
            "center" | "middle" | "center-center" | "middle-middle" => {
                (half(self.width) + offset_x, half(self.height) + offset_y)
            }
            _ => (offset_x, offset_y),
        };
    }

    /// `relativePositionTo()`.
    pub(crate) fn relative_position_to(&self, rectangle: &Rectangle) -> (i64, i64) {
        (self.pivot.0 - rectangle.pivot.0, self.pivot.1 - rectangle.pivot.1)
    }

    /// `alignPivotTo()`: where the rectangle lies in a size when both are held by the same named position.
    pub(crate) fn align_pivot_to(mut self, size: &Rectangle, position: &str) -> Rectangle {
        let mut reference = Rectangle::new(size.width, size.height);

        reference.move_pivot(position, 0, 0);
        self.move_pivot(position, 0, 0);
        self.pivot = reference.relative_position_to(&self);

        self
    }

    /// `RectangleResizer::getProportionalWidth()`.
    fn proportional_width(&self, target_height: Option<i64>) -> Result<i64, FileProviderError> {
        match target_height {
            Some(target_height) => Ok(((target_height as f64) * self.aspect_ratio()?).round().max(1.0) as i64),
            None => Ok(self.width),
        }
    }

    /// `RectangleResizer::getProportionalHeight()`.
    fn proportional_height(&self, target_width: Option<i64>) -> Result<i64, FileProviderError> {
        match target_width {
            Some(target_width) => {
                let aspect_ratio = self.aspect_ratio()?;

                if aspect_ratio == 0.0 {
                    Err(FileProviderError::division_by_zero())
                } else {
                    Ok(((target_width as f64) / aspect_ratio).round().max(1.0) as i64)
                }
            }
            None => Ok(self.height),
        }
    }

    /// `scale()`: the size brought to a width, to a height, or inside both, its proportions kept.
    pub(crate) fn scale(&self, width: Option<i64>, height: Option<i64>) -> Result<Rectangle, FileProviderError> {
        check_target(width, height)?;

        let mut resized = Rectangle::new(self.width, self.height);

        if let (Some(target_width), Some(target_height)) = (width, height) {
            resized.width = self.proportional_width(height)?.min(target_width);
            resized.height = self.proportional_height(width)?.min(target_height);
        } else if let Some(target_width) = width {
            resized.width = target_width;
            resized.height = self.proportional_height(width)?;
        } else if let Some(target_height) = height {
            resized.width = self.proportional_width(height)?;
            resized.height = target_height;
        }

        Ok(resized)
    }

    /// `contain()`: the size brought inside a width and a height, its proportions kept, one of its sides on theirs.
    pub(crate) fn contain(&self, width: i64, height: i64) -> Result<Rectangle, FileProviderError> {
        check_target(Some(width), Some(height))?;

        let mut resized = Rectangle::new(width, self.proportional_height(Some(width))?);

        if resized.fits_into(width, height) == false {
            resized.width = self.proportional_width(Some(height))?;
            resized.height = height;
        }

        Ok(resized)
    }

    /// `resize()`: the width and the height as they are told.
    pub(crate) fn resize(&self, width: i64, height: i64) -> Result<Rectangle, FileProviderError> {
        check_target(Some(width), Some(height))?;

        Ok(Rectangle::new(width, height))
    }
}

/// The constructor of `RectangleResizer`: a width, then a height, below 1 are refused.
fn check_target(width: Option<i64>, height: Option<i64>) -> Result<(), FileProviderError> {
    if width.is_some_and(|width| width < 1) == true {
        Err(FileProviderError::geometry(
            "The width you specify must be greater than or equal to 1.",
        ))
    } else if height.is_some_and(|height| height < 1) == true {
        Err(FileProviderError::geometry(
            "The height you specify must be greater than or equal to 1.",
        ))
    } else {
        Ok(())
    }
}

/// The rectangle of an image in the box of its rotation — `RotateModifier::modifyFrame()` of the GD driver: a
/// rectangle of the size of the image, centered on the pivot of the box (`Polygon::align()`, `valign()`), its
/// corners turned around it by `angle` degrees and cut to integers (`Polygon::rotate()`).
pub(crate) fn rotation_cutout(width: i64, height: i64, container: &Rectangle, angle: f64) -> [(i32, i32); 4] {
    let pivot = container.pivot;
    let left = pivot.0 - (width - half(width));
    let top = pivot.1 + half(height);
    let radians = (angle / 180.0) * std::f64::consts::PI;
    let sine = radians.sin();
    let cosine = radians.cos();

    [
        (left, top),
        (left + width, top),
        (left + width, top - height),
        (left, top - height),
    ]
    .map(|(x, y)| {
        let x = (x - pivot.0) as f64;
        let y = (y - pivot.1) as f64;

        (
            ((x * cosine - y * sine) + (pivot.0 as f64)) as i32,
            ((x * sine + y * cosine) + (pivot.1 as f64)) as i32,
        )
    })
}
