// SPDX-License-Identifier: AGPL-3.0-only

import { render } from 'svelte/server';
import { describe, expect, it, vi } from 'vitest';
import type { TranslationSource } from './api.ts';
import ArticleOrigin from './ArticleOrigin.svelte';

const REVISION_ID = '01a28e00-0000-7000-8000-000000000003';

vi.mock('$app/state', () => import('#lib/testing/page-state.ts'));

function readText(body: string): string {
	return body
		.replaceAll(/<[^>]+>/g, ' ')
		.replaceAll(/\s+/g, ' ')
		.trim();
}

function renderOrigin(source: Partial<TranslationSource> = {}) {
	return render(ArticleOrigin, {
		props: {
			source: {
				articleId: REVISION_ID,
				revisionId: REVISION_ID,
				language: 'de',
				slug: 'granit',
				title: 'Granit',
				createdAt: '2026-12-17T14:08:00Z',
				...source
			}
		}
	}).body;
}

describe('ArticleOrigin', () => {
	it('names the exact source revision and its contributors', () => {
		const body = renderOrigin();

		expect(readText(body)).toBe(
			'Translation of “ Granit ” (German), version of December 17, 2026 · Contributors'
		);
		expect(body).toContain(`href="/articles/de/granit/revisions/${REVISION_ID}"`);
		expect(body).toContain('href="/articles/de/granit/history"');
		expect(body).toContain('<time datetime="2026-12-17T14:08:00Z">');
	});

	it('marks the language and direction of the title', () => {
		expect(renderOrigin()).toContain('<bdi lang="de" dir="ltr">Granit</bdi>');
		expect(renderOrigin({ language: 'ar', title: 'غرانيت' })).toContain(
			'<bdi lang="ar" dir="rtl">غرانيت</bdi>'
		);
	});

	it('escapes HTML in the title', () => {
		const body = renderOrigin({ title: '<img src=x>' });

		expect(body).not.toContain('<img');
		expect(body).toContain('&lt;img src=x>');
	});
});
