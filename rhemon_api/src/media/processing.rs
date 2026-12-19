// SPDX-License-Identifier: AGPL-3.0-only

use std::io::Cursor;

use axum::body::Bytes;
use fast_image_resize::{
    FilterType, PixelType, ResizeAlg, ResizeOptions, Resizer,
    images::{Image, ImageRef},
};
use image::{
    DynamicImage, ExtendedColorType, ImageDecoder, ImageEncoder, ImageError, ImageReader, Limits,
    codecs::{jpeg::JpegEncoder, webp::WebPEncoder},
    metadata::Orientation,
};

use super::{Checksum, ImageFormat, VariantFormat, VariantName};

const JPEG_QUALITY: u8 = 85;
const DECODER_BYTES_PER_PIXEL: u64 = 8;

#[derive(Debug, Clone, Copy)]
pub(super) struct ImageLimits {
    pub(super) max_pixels: u64,
    pub(super) max_dimension: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub(super) enum ImageRejection {
    #[error("the file is not a valid image of its declared format")]
    InvalidImage,
    #[error("the image exceeds the allowed dimensions")]
    TooLarge,
}

impl ImageRejection {
    pub(super) fn code(self) -> &'static str {
        match self {
            Self::InvalidImage => "invalid_image",
            Self::TooLarge => "image_too_large",
        }
    }
}

pub(super) struct ProcessedImage {
    pub(super) width: u32,
    pub(super) height: u32,
    pub(super) variants: Vec<EncodedVariant>,
}

pub(super) struct EncodedVariant {
    pub(super) name: VariantName,
    pub(super) format: VariantFormat,
    pub(super) width: u32,
    pub(super) height: u32,
    pub(super) data: Bytes,
    pub(super) checksum: Checksum,
}

struct Pixels {
    width: u32,
    height: u32,
    data: Vec<u8>,
    layout: PixelLayout,
}

#[derive(Clone, Copy)]
enum PixelLayout {
    Rgb,
    Rgba,
}

impl PixelLayout {
    fn resize_type(self) -> PixelType {
        match self {
            Self::Rgb => PixelType::U8x3,
            Self::Rgba => PixelType::U8x4,
        }
    }

    fn color_type(self) -> ExtendedColorType {
        match self {
            Self::Rgb => ExtendedColorType::Rgb8,
            Self::Rgba => ExtendedColorType::Rgba8,
        }
    }
}

pub(super) fn process_image(
    data: &[u8],
    format: ImageFormat,
    limits: ImageLimits,
) -> Result<ProcessedImage, ImageRejection> {
    let output = VariantFormat::for_source(format);
    let pixels = decode(data, format, limits, output)?;
    let mut variants: Vec<EncodedVariant> = Vec::with_capacity(VariantName::ALL.len());
    let mut resizer = Resizer::new();
    for name in VariantName::ALL {
        let (width, height) = fit_within(pixels.width, pixels.height, name.max_edge());
        if variants
            .last()
            .is_some_and(|previous| (previous.width, previous.height) == (width, height))
        {
            continue;
        }
        let data = Bytes::from(if (width, height) == (pixels.width, pixels.height) {
            encode(&pixels, output)?
        } else {
            encode(&resize(&mut resizer, &pixels, width, height)?, output)?
        });
        variants.push(EncodedVariant {
            name,
            format: output,
            width,
            height,
            checksum: Checksum::of(&data),
            data,
        });
    }
    Ok(ProcessedImage {
        width: pixels.width,
        height: pixels.height,
        variants,
    })
}

fn decode(
    data: &[u8],
    format: ImageFormat,
    limits: ImageLimits,
    output: VariantFormat,
) -> Result<Pixels, ImageRejection> {
    let mut reader = ImageReader::with_format(Cursor::new(data), codec_format(format));
    let mut decoder_limits = Limits::default();
    decoder_limits.max_image_width = Some(limits.max_dimension);
    decoder_limits.max_image_height = Some(limits.max_dimension);
    decoder_limits.max_alloc = Some(limits.max_pixels.saturating_mul(DECODER_BYTES_PER_PIXEL));
    reader.limits(decoder_limits);

    let mut decoder = reader.into_decoder().map_err(reject)?;
    let (width, height) = decoder.dimensions();
    if u64::from(width) * u64::from(height) > limits.max_pixels {
        return Err(ImageRejection::TooLarge);
    }
    let orientation = decoder.orientation().unwrap_or(Orientation::NoTransforms);
    let mut image = DynamicImage::from_decoder(decoder).map_err(reject)?;
    image.apply_orientation(orientation);

    let keep_alpha = output == VariantFormat::Webp && image.color().has_alpha();
    let (width, height) = (image.width(), image.height());
    let (data, layout) = if keep_alpha {
        (image.into_rgba8().into_raw(), PixelLayout::Rgba)
    } else {
        (image.into_rgb8().into_raw(), PixelLayout::Rgb)
    };
    Ok(Pixels {
        width,
        height,
        data,
        layout,
    })
}

fn resize(
    resizer: &mut Resizer,
    pixels: &Pixels,
    width: u32,
    height: u32,
) -> Result<Pixels, ImageRejection> {
    let pixel_type = pixels.layout.resize_type();
    let source = ImageRef::new(pixels.width, pixels.height, &pixels.data, pixel_type)
        .map_err(|_| ImageRejection::InvalidImage)?;
    let mut target = Image::new(width, height, pixel_type);
    let options = ResizeOptions::new().resize_alg(ResizeAlg::Convolution(FilterType::Lanczos3));
    resizer
        .resize(&source, &mut target, &options)
        .map_err(|_| ImageRejection::InvalidImage)?;
    Ok(Pixels {
        width,
        height,
        data: target.into_vec(),
        layout: pixels.layout,
    })
}

fn encode(pixels: &Pixels, format: VariantFormat) -> Result<Vec<u8>, ImageRejection> {
    let mut output = Vec::new();
    let color = pixels.layout.color_type();
    let result = match format {
        VariantFormat::Jpeg => JpegEncoder::new_with_quality(&mut output, JPEG_QUALITY)
            .write_image(&pixels.data, pixels.width, pixels.height, color),
        VariantFormat::Webp => WebPEncoder::new_lossless(&mut output).write_image(
            &pixels.data,
            pixels.width,
            pixels.height,
            color,
        ),
    };
    result.map_err(|_| ImageRejection::InvalidImage)?;
    Ok(output)
}

fn fit_within(width: u32, height: u32, max_edge: u32) -> (u32, u32) {
    let longest = width.max(height);
    if longest <= max_edge {
        return (width, height);
    }
    let scale = |side: u32| {
        let scaled =
            (u64::from(side) * u64::from(max_edge) + u64::from(longest) / 2) / u64::from(longest);
        u32::try_from(scaled).unwrap_or(max_edge).max(1)
    };
    (scale(width), scale(height))
}

fn codec_format(format: ImageFormat) -> image::ImageFormat {
    match format {
        ImageFormat::Jpeg => image::ImageFormat::Jpeg,
        ImageFormat::Png => image::ImageFormat::Png,
        ImageFormat::Webp => image::ImageFormat::WebP,
    }
}

fn reject(error: ImageError) -> ImageRejection {
    match error {
        ImageError::Limits(_) => ImageRejection::TooLarge,
        _ => ImageRejection::InvalidImage,
    }
}

#[cfg(test)]
mod tests {
    use image::{ImageBuffer, Rgb, Rgba};

    use super::*;

    const LIMITS: ImageLimits = ImageLimits {
        max_pixels: 40_000_000,
        max_dimension: 16_384,
    };

    fn png(width: u32, height: u32) -> Vec<u8> {
        let image = ImageBuffer::from_fn(width, height, |x, y| {
            Rgba([(x % 256) as u8, (y % 256) as u8, 90, 200])
        });
        let mut data = Vec::new();
        DynamicImage::ImageRgba8(image)
            .write_to(&mut Cursor::new(&mut data), image::ImageFormat::Png)
            .unwrap();
        data
    }

    fn jpeg_with_exif(width: u32, height: u32, exif: &[u8]) -> Vec<u8> {
        let image = ImageBuffer::from_fn(width, height, |x, _| Rgb([(x % 256) as u8, 40, 80]));
        let mut data = Vec::new();
        let mut encoder = JpegEncoder::new_with_quality(&mut data, 90);
        encoder.set_exif_metadata(exif.to_vec()).unwrap();
        encoder
            .write_image(image.as_raw(), width, height, ExtendedColorType::Rgb8)
            .unwrap();
        data
    }

    fn exif_with_orientation(orientation: u8) -> Vec<u8> {
        let mut exif = b"II*\0\x08\0\0\0\x01\0\x12\x01\x03\0\x01\0\0\0".to_vec();
        exif.extend_from_slice(&[orientation, 0, 0, 0, 0, 0, 0, 0]);
        exif
    }

    #[test]
    fn fits_images_within_the_longest_edge() {
        assert_eq!(fit_within(4000, 3000, 1280), (1280, 960));
        assert_eq!(fit_within(3000, 4000, 320), (240, 320));
        assert_eq!(fit_within(10_000, 1, 320), (320, 1));
        assert_eq!(fit_within(800, 600, 1280), (800, 600));
    }

    #[test]
    fn builds_variants_without_upscaling() {
        let processed = process_image(&png(1600, 900), ImageFormat::Png, LIMITS).unwrap();

        assert_eq!((processed.width, processed.height), (1600, 900));
        let sizes: Vec<_> = processed
            .variants
            .iter()
            .map(|variant| (variant.name, variant.width, variant.height))
            .collect();
        assert_eq!(
            sizes,
            [
                (VariantName::Small, 320, 180),
                (VariantName::Medium, 1280, 720),
                (VariantName::Large, 1600, 900),
            ]
        );
        assert!(
            processed
                .variants
                .iter()
                .all(|variant| variant.format == VariantFormat::Webp)
        );
    }

    #[test]
    fn skips_variants_identical_to_smaller_ones() {
        let processed = process_image(&png(200, 100), ImageFormat::Png, LIMITS).unwrap();

        assert_eq!(processed.variants.len(), 1);
        assert_eq!(processed.variants[0].name, VariantName::Small);
    }

    #[test]
    fn applies_orientation_and_strips_metadata() {
        let exif = exif_with_orientation(6);
        let source = jpeg_with_exif(64, 32, &exif);
        assert!(source.windows(4).any(|window| window == b"Exif"));

        let processed = process_image(&source, ImageFormat::Jpeg, LIMITS).unwrap();

        assert_eq!((processed.width, processed.height), (32, 64));
        let variant = &processed.variants[0];
        assert_eq!(variant.format, VariantFormat::Jpeg);
        assert!(!variant.data.windows(4).any(|window| window == b"Exif"));
        assert_eq!(ImageFormat::sniff(&variant.data), Some(ImageFormat::Jpeg));
    }

    #[test]
    fn rejects_images_beyond_the_pixel_limit() {
        let limits = ImageLimits {
            max_pixels: 10_000,
            max_dimension: 16_384,
        };

        let result = process_image(&png(200, 100), ImageFormat::Png, limits);

        assert_eq!(result.err(), Some(ImageRejection::TooLarge));
    }

    fn crc32(bytes: &[u8]) -> u32 {
        let mut crc = u32::MAX;
        for byte in bytes {
            crc ^= u32::from(*byte);
            for _ in 0..8 {
                crc = if crc & 1 == 1 {
                    (crc >> 1) ^ 0xEDB8_8320
                } else {
                    crc >> 1
                };
            }
        }
        !crc
    }

    fn png_declaring(width: u32, height: u32) -> Vec<u8> {
        let mut data = png(16, 16);
        data[16..20].copy_from_slice(&width.to_be_bytes());
        data[20..24].copy_from_slice(&height.to_be_bytes());
        let crc = crc32(&data[12..29]);
        data[29..33].copy_from_slice(&crc.to_be_bytes());
        data
    }

    #[test]
    fn rejects_decompression_bombs_from_their_header() {
        for (width, height) in [(100_000, 100_000), (10_000, 10_000), (16_384, 2_500)] {
            let result = process_image(&png_declaring(width, height), ImageFormat::Png, LIMITS);

            assert_eq!(
                result.err(),
                Some(ImageRejection::TooLarge),
                "{width}x{height}"
            );
        }
    }

    #[test]
    fn rejects_corrupt_and_mismatched_files() {
        let mut truncated = png(64, 64);
        truncated.truncate(truncated.len() / 2);

        for (data, format) in [
            (truncated, ImageFormat::Png),
            (png(16, 16), ImageFormat::Jpeg),
            (b"RIFF\x10\0\0\0WEBPVP8 garbage".to_vec(), ImageFormat::Webp),
        ] {
            assert_eq!(
                process_image(&data, format, LIMITS).err(),
                Some(ImageRejection::InvalidImage)
            );
        }
    }
}
