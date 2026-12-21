// SPDX-License-Identifier: AGPL-3.0-only

import { render } from 'svelte/server';
import { describe, expect, it, vi } from 'vitest';
import {
	ARTICLE_ID,
	createChange,
	createChangeArticle,
	PARENT_ID,
	REVISION_ID
} from '#lib/testing/changes.ts';
import type { Change } from './api.ts';
import ChangeEntry from './ChangeEntry.svelte';
import ChangeLog from './ChangeLog.svelte';

vi.mock('$app/state', () => import('#lib/testing/page-state.ts'));

function renderEntry(change: Change, showsActor = true): string {
	return render(ChangeEntry, { props: { change, showsActor } }).body;
}

function readText(body: string): string {
	return body
		.replaceAll(/<!--.*?-->/g, '')
		.replaceAll(/<[^>]+>/g, ' ')
		.replaceAll(/\s+/g, ' ')
		.trim();
}

describe('ChangeEntry', () => {
	it('shows time, title, change type, user and summary of an edit', () => {
		const html = renderEntry(createChange());

		expect(html).toMatch(/<time [^>]*datetime="2026-12-18T14:32:00Z"[^>]*>\s*14:32\s*<\/time>/);
		expect(html).toMatch(/<a [^>]*href="\/articles\/en\/granite"[^>]*>\s*Granite\s*<\/a>/);
		expect(html).toMatch(/<a href="[^"]*\/@ada"[^>]*>ada<\/a>/);
		expect(readText(html)).toContain('Edited');
		expect(readText(html)).toContain('by ada');
		expect(readText(html)).toContain('Add the melting point');
	});

	it('links the revision and the comparison with its parent', () => {
		const html = renderEntry(createChange());

		expect(html).toContain(`href="/articles/en/granite/revisions/${REVISION_ID}"`);
		expect(html).toContain(`href="/articles/en/granite/compare?to=${REVISION_ID}"`);
		expect(readText(html)).toContain('Revision of Granite');
		expect(readText(html)).toContain('Compare of Granite');
	});

	it('offers no comparison for a revision without a parent', () => {
		const html = renderEntry(
			createChange({
				kind: 'created',
				revision: { ...createChange().revision!, parentId: null }
			})
		);

		expect(html).toContain('/revisions/');
		expect(html).not.toContain('/compare');
		expect(readText(html)).toContain('Created');
	});

	it('shows neutral text without an actor', () => {
		const html = renderEntry(createChange({ actor: null }));

		expect(readText(html)).toContain('by an unknown account');
		expect(html).not.toContain('/@');
	});

	it('leaves out the user when the list belongs to one account', () => {
		const html = renderEntry(createChange(), false);

		expect(html).not.toContain('/@ada');
		expect(readText(html)).not.toContain('by ');
	});

	it('shows a redacted title and summary with neutral text', () => {
		const html = renderEntry(
			createChange({
				article: createChangeArticle({ title: '', titleRedacted: true }),
				revision: { ...createChange().revision!, summary: '', summaryRedacted: true }
			})
		);

		expect(readText(html)).toContain('Untitled article');
		expect(readText(html)).toContain('Summary removed');
		expect(html).not.toMatch(/<a [^>]*lang="en"[^>]*>\s*Untitled/);
	});

	it('marks title and summary with the language of the article', () => {
		const html = renderEntry(
			createChange({
				article: createChangeArticle({ language: 'ar', slug: 'gharanit', title: 'غرانيت' })
			})
		);

		expect(html).toMatch(/<a [^>]*lang="ar" dir="rtl"[^>]*>\s*غرانيت\s*<\/a>/);
		expect(html).toMatch(/<p class="detail[^"]*" lang="ar" dir="rtl">Add the melting point<\/p>/);
	});

	it('hints at restored, reverted and translated revisions', () => {
		const restored = renderEntry(
			createChange({
				kind: 'restored',
				revision: { ...createChange().revision!, restoredFromRevisionId: PARENT_ID }
			})
		);
		const reverted = renderEntry(
			createChange({
				kind: 'reverted',
				revision: { ...createChange().revision!, revertedRevisionId: PARENT_ID }
			})
		);
		const translated = renderEntry(
			createChange({
				kind: 'translated',
				revision: {
					...createChange().revision!,
					translationSource: { articleId: ARTICLE_ID, revisionId: PARENT_ID }
				}
			})
		);

		expect(restored).toContain(`href="/articles/en/granite/revisions/${PARENT_ID}"`);
		expect(readText(restored)).toContain('Restored from an earlier revision');
		expect(reverted).toContain(`href="/articles/en/granite/revisions/${PARENT_ID}"`);
		expect(readText(reverted)).toContain('Undid an earlier revision');
		expect(translated).toContain(`href="/articles/${ARTICLE_ID}/revisions/${PARENT_ID}"`);
		expect(readText(translated)).toContain('Translated from another article');
	});

	it('shows previous and new language and address like the address history', () => {
		const html = renderEntry(
			createChange({
				kind: 'language_changed',
				revision: null,
				details: {
					type: 'address',
					previousLanguage: 'en',
					language: 'de',
					previousSlug: 'granite',
					slug: 'granit',
					reason: 'Wrong language',
					reasonRedacted: false
				}
			})
		);

		expect(readText(html)).toContain('Language changed from English to German');
		expect(readText(html)).toContain(
			'Address changed from /articles/en/granite to /articles/de/granit'
		);
		expect(readText(html)).toContain('Reason: Wrong language');
		expect(html).not.toContain('/revisions/');
	});

	it('shows redacted reasons and removed addresses neutrally', () => {
		const html = renderEntry(
			createChange({
				kind: 'address_changed',
				revision: null,
				details: {
					type: 'address',
					previousLanguage: 'en',
					language: 'en',
					previousSlug: null,
					slug: 'granite',
					reason: null,
					reasonRedacted: true
				}
			})
		);

		expect(readText(html)).toContain('a removed address');
		expect(readText(html)).toContain('Reason removed');
	});

	it('shows previous and new text kind', () => {
		const html = renderEntry(
			createChange({
				kind: 'text_kind_changed',
				revision: null,
				details: { type: 'text_kind', previousTextKind: 'article', textKind: 'essay' }
			})
		);

		expect(readText(html)).toContain('Text type changed from Article to Essay');
	});

	it.each([
		['translation_linked', 'Linked with Granit (German)'],
		['translation_unlinked', 'Removed from the language versions of Granit (German)']
	])('shows the other article of %s as a link', (kind, text) => {
		const html = renderEntry(
			createChange({
				kind,
				revision: null,
				details: {
					type: 'translation',
					linkedArticle: createChangeArticle({ language: 'de', slug: 'granit', title: 'Granit' })
				}
			})
		);

		expect(readText(html)).toContain(text);
		expect(html).toContain('href="/articles/de/granit"');
	});

	it('shows an unlink without an article', () => {
		const html = renderEntry(
			createChange({
				kind: 'translation_unlinked',
				revision: null,
				details: { type: 'translation', linkedArticle: null }
			})
		);

		expect(readText(html)).toContain('Removed from the language versions');
	});

	it('shows an unknown kind neutrally with article and user', () => {
		const html = renderEntry(createChange({ kind: 'protected', revision: null, details: null }));

		expect(readText(html)).toContain('Other change');
		expect(readText(html)).toContain('Granite');
		expect(readText(html)).toContain('by ada');
		expect(html).not.toContain('/revisions/');
	});
});

describe('ChangeLog', () => {
	it('groups entries under a heading for their UTC day', () => {
		const { body } = render(ChangeLog, {
			props: {
				changes: [
					createChange({ id: 'a', createdAt: '2026-12-18T23:30:00Z' }),
					createChange({ id: 'b', createdAt: '2026-12-17T08:05:00Z' })
				]
			}
		});

		const headings = [...body.matchAll(/<h2[^>]*>[\s\S]*?<\/h2>/g)].map(([heading]) =>
			readText(heading)
		);
		expect(headings).toEqual(['December 18, 2026', 'December 17, 2026']);
		expect(body.match(/<li[ >]/g)).toHaveLength(2);
		expect(body).toMatch(/>\s*23:30\s*</);
		expect(body).toMatch(/>\s*08:05\s*</);
	});
});
