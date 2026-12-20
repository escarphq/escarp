// SPDX-License-Identifier: AGPL-3.0-only

import { defineParams } from '@sveltejs/kit/params';
import { isLanguageSegment } from '#lib/features/articles/language-segment.ts';
import { baseLocale, isLocale } from '#lib/paraglide/runtime.js';

export const params = defineParams({
	content_language: (segment) => (isLanguageSegment(segment) ? segment : undefined),
	help_language: (segment) => (isLocale(segment) && segment !== baseLocale ? segment : undefined)
});
