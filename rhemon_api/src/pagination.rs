// SPDX-License-Identifier: AGPL-3.0-only

use std::fmt;

use uuid::Uuid;

const DEFAULT_PAGE_SIZE: u8 = 50;
const MAX_PAGE_SIZE: u8 = 100;
pub(crate) const MAX_CURSOR_TIMESTAMP_MICROS: i64 = 253_402_300_800_000_000;
pub(crate) const EXPORT_PAGE_SIZE: i64 = 100;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PageSize(u8);

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("page size must be between 1 and 100")]
pub struct PageSizeError;

impl PageSize {
    pub(crate) const LARGEST: Self = Self(MAX_PAGE_SIZE);

    pub fn new(size: u32) -> Result<Self, PageSizeError> {
        u8::try_from(size)
            .ok()
            .filter(|size| (1..=MAX_PAGE_SIZE).contains(size))
            .map(Self)
            .ok_or(PageSizeError)
    }

    pub fn parse(limit: Option<&str>) -> Result<Self, PageSizeError> {
        match limit {
            None => Ok(Self::default()),
            Some(limit) => limit.parse().map_err(|_| PageSizeError).and_then(Self::new),
        }
    }

    pub fn get(self) -> u8 {
        self.0
    }
}

impl Default for PageSize {
    fn default() -> Self {
        Self(DEFAULT_PAGE_SIZE)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct TimestampCursor {
    pub(crate) micros: i64,
    pub(crate) id: Uuid,
}

impl TimestampCursor {
    pub(crate) fn parse(input: &str) -> Option<Self> {
        let (micros, id) = input.split_once('.')?;
        let micros = micros
            .parse()
            .ok()
            .filter(|micros| (0..MAX_CURSOR_TIMESTAMP_MICROS).contains(micros))?;
        let id = Uuid::try_parse(id).ok()?;
        Some(Self { micros, id })
    }
}

impl fmt::Display for TimestampCursor {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}.{}", self.micros, self.id.simple())
    }
}

pub(crate) struct ExportPage<T, C> {
    pub(crate) entries: Vec<T>,
    pub(crate) next: Option<C>,
}

impl<T, C> ExportPage<T, C> {
    pub(crate) fn from_rows(rows: Vec<T>, cursor_of: impl FnOnce(&T) -> C) -> Self {
        let is_full = i64::try_from(rows.len()).is_ok_and(|count| count >= EXPORT_PAGE_SIZE);
        let next = rows.last().filter(|_| is_full).map(cursor_of);
        Self {
            entries: rows,
            next,
        }
    }

    pub(crate) fn map<U>(self, convert: impl FnMut(T) -> U) -> ExportPage<U, C> {
        ExportPage {
            entries: self.entries.into_iter().map(convert).collect(),
            next: self.next,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bounds_the_page_size() {
        assert_eq!(PageSize::default().get(), 50);
        assert_eq!(PageSize::new(100).unwrap().get(), 100);
        assert_eq!(PageSize::new(0), Err(PageSizeError));
        assert_eq!(PageSize::new(101), Err(PageSizeError));
    }

    #[test]
    fn continues_only_after_full_export_pages() {
        let full = ExportPage::from_rows((1..=EXPORT_PAGE_SIZE).collect(), |last| *last);
        assert_eq!(full.next, Some(EXPORT_PAGE_SIZE));

        let partial = ExportPage::from_rows((1..EXPORT_PAGE_SIZE).collect(), |last| *last);
        assert_eq!(partial.next, None);
        assert_eq!(
            ExportPage::from_rows(Vec::<i64>::new(), |last| *last).next,
            None
        );
    }
}
