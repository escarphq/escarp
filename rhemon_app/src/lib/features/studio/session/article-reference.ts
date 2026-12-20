// SPDX-License-Identifier: AGPL-3.0-only

import { createArticleReference, resolveArticlePath } from '#lib/features/articles/address.ts';
import { isLanguageSegment } from '#lib/features/articles/language-segment.ts';

const PLAIN_REFERENCE = /^[^\s/?#]+$/;

function readSegments(input: string): string[] | undefined {
	try {
		const [path] = (input.startsWith('/') ? input : new URL(input).pathname).split(/[?#]/);
		return path.split('/').slice(1).map(decodeURIComponent);
	} catch {
		return undefined;
	}
}

function isSubpage(page: string, detail: string | undefined): boolean {
	return (page === 'history' && detail === 'language') || (page === 'revisions' && Boolean(detail));
}

function readArticleSegments([first, second, third]: readonly string[]): string | undefined {
	if (!first) return undefined;
	return second && isLanguageSegment(first) && !isSubpage(second, third)
		? createArticleReference({ language: first, slug: second })
		: first;
}

export function readArticleReference(input: string): string | undefined {
	const trimmed = input.trim();
	if (PLAIN_REFERENCE.test(trimmed)) return trimmed;
	const [area, ...segments] = readSegments(trimmed) ?? [];
	if (area === 'studio') return segments.at(0) || undefined;
	return area === 'articles' ? readArticleSegments(segments) : undefined;
}

export function describeArticleUrl(language: string, slug: string): string {
	return new URL(resolveArticlePath({ language, slug }), location.href).href;
}
