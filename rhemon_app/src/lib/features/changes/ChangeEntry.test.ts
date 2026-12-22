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
import { readRenderedText } from '#lib/testing/rendered-text.ts';
import type { Change } from './api.ts';
import ChangeEntry from './ChangeEntry.svelte';
import ChangeLog from './ChangeLog.svelte';

vi.mock('$app/state', () => import('#lib/testing/page-state.ts'));

function renderEntry(change: Change, showsActor = true): string {
	return render(ChangeEntry, { props: { change, showsActor } }).body;
}

describe('ChangeEntry', () => {
	it('shows time, title, change type, user and summary of an edit', () => {
		const html = renderEntry(createChange());

		expect(html).toMatch(/<time [^>]*datetime="2026-12-18T14:32:00Z"[^>]*>\s*14:32\s*<\/time>/);
		expect(html).toMatch(/<a [^>]*href="\/articles\/en\/granite"[^>]*>\s*Granite\s*<\/a>/);
		expect(html).toMatch(/<a href="[^"]*\/@ada"[^>]*>ada<\/a>/);
		expect(readRenderedText(html, ' ')).toContain('Edited');
		expect(readRenderedText(html, ' ')).toContain('Add the melting point');
	});

	it('labels a bot as a bot and a person not at all', () => {
		const bot = renderEntry(
			createChange({ actor: { id: 'bot', username: 'linkfixbot', kind: 'bot' } })
		);

		expect(readRenderedText(bot, ' ')).toMatch(/linkfixbot\s+Bot/);
		expect(bot).toMatch(/<img class="icon[^"]*" [^>]*alt=""/);
		expect(renderEntry(createChange())).not.toContain('bot-label');
	});

	it('links the revision and the comparison with its parent', () => {
		const html = renderEntry(createChange());

		expect(html).toContain(`href="/articles/en/granite/revisions/${REVISION_ID}"`);
		expect(html).toContain(`href="/articles/en/granite/compare?to=${REVISION_ID}"`);
		expect(readRenderedText(html, ' ')).toContain('Revision of Granite');
		expect(readRenderedText(html, ' ')).toContain('Compare of Granite');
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
		expect(readRenderedText(html, ' ')).toContain('Created');
	});

	it('shows neutral text without an actor', () => {
		const html = renderEntry(createChange({ actor: null }));

		expect(readRenderedText(html, ' ')).toContain('Unknown account');
		expect(html).not.toContain('/@');
	});

	it('leaves out the user when the list belongs to one account', () => {
		const html = renderEntry(createChange(), false);

		expect(html).not.toContain('/@ada');
		expect(readRenderedText(html, ' ')).not.toContain('Unknown account');
	});

	it('shows a redacted title and summary with neutral text', () => {
		const html = renderEntry(
			createChange({
				article: createChangeArticle({ title: '', titleRedacted: true }),
				revision: { ...createChange().revision!, summary: '', summaryRedacted: true }
			})
		);

		expect(readRenderedText(html, ' ')).toContain('Untitled article');
		expect(readRenderedText(html, ' ')).toContain('Summary removed');
		expect(html).not.toMatch(/<a [^>]*lang="en"[^>]*>\s*Untitled/);
	});

	it('marks title and summary with the language of the article', () => {
		const html = renderEntry(
			createChange({
				article: createChangeArticle({ language: 'ar', slug: 'gharanit', title: 'غرانيت' })
			})
		);

		expect(html).toMatch(/<a [^>]*lang="ar" dir="rtl"[^>]*>\s*غرانيت\s*<\/a>/);
		expect(html).toMatch(/<p class="note[^"]*" lang="ar" dir="rtl">Add the melting point<\/p>/);
	});

	it('names the language only when it differs from the interface language', () => {
		const german = createChangeArticle({ language: 'de', slug: 'granit', title: 'Granit' });

		expect(readRenderedText(renderEntry(createChange({ article: german })), ' ')).toContain(
			'Granit German'
		);
		expect(readRenderedText(renderEntry(createChange()), ' ')).not.toContain('English');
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
		expect(readRenderedText(restored)).toContain('Restored from an earlier revision');
		expect(reverted).toContain(`href="/articles/en/granite/revisions/${PARENT_ID}"`);
		expect(readRenderedText(reverted)).toContain('Undid an earlier revision');
		expect(translated).toContain(`href="/articles/${ARTICLE_ID}/revisions/${PARENT_ID}"`);
		expect(readRenderedText(translated)).toContain('Translated from another article');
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

		expect(readRenderedText(html, ' ')).toContain('Language changed from English to German');
		expect(readRenderedText(html, ' ')).toContain(
			'Address changed from /articles/en/granite to /articles/de/granit'
		);
		expect(readRenderedText(html, ' ')).toContain('Reason: Wrong language');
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

		expect(readRenderedText(html, ' ')).toContain('a removed address');
		expect(readRenderedText(html, ' ')).toContain('Reason removed');
	});

	it('shows previous and new text kind', () => {
		const html = renderEntry(
			createChange({
				kind: 'text_kind_changed',
				revision: null,
				details: { type: 'text_kind', previousTextKind: 'article', textKind: 'essay' }
			})
		);

		expect(readRenderedText(html, ' ')).toContain('Text type changed from Article to Essay');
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

		expect(readRenderedText(html, ' ')).toContain(text);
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

		expect(readRenderedText(html, ' ')).toContain('Removed from the language versions');
	});

	it('shows an unknown kind neutrally with article and user', () => {
		const html = renderEntry(createChange({ kind: 'protected', revision: null, details: null }));

		expect(readRenderedText(html, ' ')).toContain('Other change');
		expect(readRenderedText(html, ' ')).toContain('Granite');
		expect(html).toMatch(/<a href="[^"]*\/@ada"[^>]*>ada<\/a>/);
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
			readRenderedText(heading)
		);
		expect(headings).toEqual(['December 18, 2026', 'December 17, 2026']);
		expect(body.match(/<li[ >]/g)).toHaveLength(2);
		expect(body).toMatch(/>\s*23:30\s*</);
		expect(body).toMatch(/>\s*08:05\s*</);
	});
});
