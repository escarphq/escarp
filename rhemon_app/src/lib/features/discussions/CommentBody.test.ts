// SPDX-License-Identifier: AGPL-3.0-only

import { render } from 'svelte/server';
import { describe, expect, it } from 'vitest';
import { readRenderedMarkup } from '#lib/testing/rendered-text.ts';
import { readCommentBody, type CommentBlock } from './body.ts';
import CommentBody from './CommentBody.svelte';

function renderBlocks(blocks: readonly CommentBlock[]): string {
	return readRenderedMarkup(render(CommentBody, { props: { blocks } }).body).replace(
		/ class="svelte-[^"]*"/g,
		''
	);
}

describe('CommentBody', () => {
	it('renders paragraphs, lists and marks as real elements', () => {
		const html = renderBlocks([
			{
				type: 'paragraph',
				content: [
					{ text: 'Plain ', marks: [] },
					{ text: 'strong', marks: [{ type: 'strong' }, { type: 'emphasis' }] },
					{ text: 'code', marks: [{ type: 'code' }] }
				]
			},
			{ type: 'list', ordered: true, items: [{ content: [{ text: 'one', marks: [] }] }] },
			{ type: 'list', ordered: false, items: [{ content: [{ text: 'dot', marks: [] }] }] }
		]);

		expect(html).toContain('<strong><em>strong</em></strong>');
		expect(html).toContain('<code>code</code>');
		expect(html).toMatch(/<ol><li dir="auto">one<\/li><\/ol>/);
		expect(html).toMatch(/<ul><li dir="auto">dot<\/li><\/ul>/);
		expect(html).toContain('<p dir="auto">');
	});

	it('marks links as untrusted user content', () => {
		const html = renderBlocks([
			{
				type: 'paragraph',
				content: [{ text: 'site', marks: [{ type: 'link', href: 'https://example.org/a?b=1' }] }]
			}
		]);

		expect(html).toContain(
			'<a href="https://example.org/a?b=1" rel="nofollow ugc noopener">site</a>'
		);
	});

	it('never turns markup in the text into elements', () => {
		const hostile = '<script>alert(1)</script><img src=x onerror=alert(1)>';

		const html = renderBlocks([{ type: 'paragraph', content: [{ text: hostile, marks: [] }] }]);

		expect(html).not.toContain('<script');
		expect(html).not.toContain('<img');
		expect(html).toContain('&lt;script');
	});

	it('renders a hostile link from the server as plain text', () => {
		const body = readCommentBody([
			{
				type: 'paragraph',
				content: [
					{ type: 'text', text: 'click', marks: [{ type: 'link', href: 'javascript:alert(1)' }] }
				]
			}
		]);

		const html = renderBlocks(body?.blocks ?? []);

		expect(html).toContain('click');
		expect(html).not.toContain('<a ');
		expect(html).not.toContain('javascript:');
	});

	it('refuses a hostile link even when it bypasses reading', () => {
		const html = renderBlocks([
			{
				type: 'paragraph',
				content: [{ text: 'x', marks: [{ type: 'link', href: 'javascript:alert(1)' }] }]
			}
		]);

		expect(html).not.toContain('<a ');
		expect(html).not.toContain('javascript:');
	});
});
