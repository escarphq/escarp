// SPDX-License-Identifier: AGPL-3.0-only

use std::ops::RangeInclusive;

pub const MAX_NODES: usize = 10_000;
pub const MAX_CONTENT_ITEMS: usize = 50_000;
pub const MAX_SOURCES: usize = 5_000;
pub const MAX_INLINE_ELEMENTS: usize = 10_000;
pub const MAX_TEXT_RUN_LENGTH: usize = 100_000;
pub const MAX_MARKS_PER_RUN: usize = 16;
pub const MAX_HREF_LENGTH: usize = 2_048;
pub const MAX_ALT_LENGTH: usize = 2_000;
pub const MAX_LOCATOR_LENGTH: usize = 200;
pub const MAX_CSL_ITEM_BYTES: usize = 64 * 1024;
pub const MAX_SECTION_DEPTH: usize = 5;
pub const MAX_TREE_DEPTH: usize = 32;
pub const MAX_DIAGNOSTICS: usize = 100;
pub const MIN_PATH_POINTS: usize = 2;
pub const MAX_PATH_POINTS: usize = 2_000;
pub const MAX_DOCUMENT_PATH_POINTS: usize = 50_000;

pub const CANVAS_WIDTH_RANGE: RangeInclusive<u32> = 320..=4_000;
pub const GROUP_WIDTH_RANGE: RangeInclusive<u32> = 1..=4_000;
pub const AUTO_LAYOUT_SPACING_RANGE: RangeInclusive<u32> = 0..=1_000;
pub const CANVAS_HEIGHT_RANGE: RangeInclusive<u32> = 1..=100_000;
pub const MAX_ARTICLE_CANVAS_HEIGHT: u32 = 50_000;
pub const MAX_PROFILE_CANVAS_HEIGHT: u32 = 20_000;
pub const FRAME_POSITION_RANGE: RangeInclusive<f64> = -100_000.0..=100_000.0;
pub const MAX_FRAME_SIZE: f64 = 100_000.0;
pub const PATH_COORDINATE_RANGE: RangeInclusive<f64> = -100_000.0..=100_000.0;
pub const MAX_STROKE_WIDTH: f64 = 1_000.0;
pub const FRAME_ROTATION_RANGE: RangeInclusive<f64> = -360.0..=360.0;
pub const FRAME_Z_RANGE: RangeInclusive<i32> = -10_000..=10_000;
