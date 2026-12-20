// SPDX-License-Identifier: AGPL-3.0-only

import {
	CONTENT_LANGUAGES,
	UNDETERMINED_LANGUAGE
} from '#lib/features/documents/content-languages.ts';

const LANGUAGE_SEGMENTS: ReadonlySet<string> = new Set(
	[UNDETERMINED_LANGUAGE, ...CONTENT_LANGUAGES].map((language) => language.toLowerCase())
);

export function isLanguageSegment(segment: string): boolean {
	return LANGUAGE_SEGMENTS.has(segment.toLowerCase());
}
