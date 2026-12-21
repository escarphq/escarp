// SPDX-License-Identifier: AGPL-3.0-only

import { render } from 'svelte/server';
import { describe, expect, it } from 'vitest';
import {
	createChangeBody,
	createComparisonBody,
	createLayoutChangeBody,
	createSourceChangeBody,
	createTextFragment
} from '#lib/testing/comparison-fixtures.ts';
import { readComparison } from './api.ts';
import ChangeList from './ChangeList.svelte';

const HOSTILE_TEXT = '<img src=x onerror="alert(1)"></ins><script>alert(1)</script>';

function renderChanges(changes: unknown[], language = 'en'): string {
	const comparison = readComparison(createComparisonBody(changes));
	if (!comparison) throw new Error('The comparison is invalid');
	return render(ChangeList, { props: { changes: comparison.changes, language, media: {} } }).body;
}

function toText(html: string): string {
	return html
		.replaceAll(/<!--.*?-->/gs, '')
		.replaceAll(/<[^>]+>/g, '')
		.replaceAll(/\s+/g, ' ');
}

describe('ChangeList', () => {
	it('marks added and removed words for sight and for screen readers', () => {
		const html = renderChanges([createChangeBody()], 'ar');

		expect(html).toMatch(/<del[^>]*>/);
		expect(html).toMatch(/<ins[^>]*>/);
		expect(toText(html)).toContain('Granite is [removed:soft][added:hard].');
		expect(html).toContain('lang="ar" dir="rtl"');
	});

	it('escapes hostile text in every position', () => {
		const html = renderChanges([
			createChangeBody({
				text: [
					{ operation: 'insert', kind: 'text', text: HOSTILE_TEXT },
					{ operation: 'equal', kind: 'citation', sources: ['atlas'], locator: HOSTILE_TEXT }
				],
				section: { node_id: 'section', title: HOSTILE_TEXT }
			}),
			createChangeBody({
				id: 'added',
				target_id: 'added',
				aspect: 'node',
				action: 'added',
				before: null,
				after: createTextFragment(HOSTILE_TEXT, [{ type: 'link', href: 'javascript:alert(1)' }]),
				text: null
			}),
			createSourceChangeBody({
				after: { csl: { title: HOSTILE_TEXT, URL: 'javascript:alert(1)' } }
			}),
			createChangeBody({ id: 'type', target_id: 'type', node_type: HOSTILE_TEXT })
		]);

		expect(html).not.toMatch(/<(img|script)/);
		expect(html).not.toContain('href="javascript:');
		expect(html).toContain('&lt;img');
	});

	it('shows redacted content only as a placeholder', () => {
		const text = toText(
			renderChanges([
				createChangeBody({ text: [{ operation: 'equal', kind: 'redaction' }] }),
				createChangeBody({
					id: 'node:other:node',
					target_id: 'other',
					node_type: 'redacted',
					aspect: 'node',
					before: { type: 'redacted' },
					after: { type: 'redacted' },
					text: null
				}),
				createSourceChangeBody({ action: 'changed', before: null, after: { redacted: true } })
			])
		);

		expect(text).toContain('[removed]');
		expect(text).toContain('Content removed');
		expect(text).toContain('Source removed');
	});

	it('states a formatting change in words', () => {
		const html = renderChanges([
			createChangeBody({
				before: createTextFragment('Granite'),
				after: createTextFragment('Granite', [{ type: 'strong' }]),
				text: [{ operation: 'equal', kind: 'text', text: 'Granite' }]
			})
		]);

		expect(html).toContain('Only the formatting changed');
		expect(html).not.toMatch(/<(ins|del)/);
	});

	it('says so when a text was not compared and offers both versions', () => {
		const text = toText(renderChanges([createChangeBody({ text: null })]));

		expect(text).toContain('could not be compared word by word');
		expect(text).toContain('Granite is soft.');
		expect(text).toContain('Granite is hard.');
	});

	it('names a change whose content is too large for the response', () => {
		const omitted = { before: null, after: null, text: null, truncated: true };
		const text = toText(
			renderChanges([createChangeBody(omitted), createSourceChangeBody(omitted)])
		);

		expect(text.match(/This change is too large to be shown here/g)).toHaveLength(2);
		expect(text).not.toContain('could not be compared word by word');
	});

	it('names a cited source that the comparison knows', () => {
		const citation = { operation: 'insert', kind: 'citation', sources: ['atlas'], locator: 'p. 4' };
		const text = toText(
			renderChanges([createChangeBody({ text: [citation] }), createSourceChangeBody()])
		);

		expect(text).toContain('[citation: Rock atlas, p. 4]');
	});

	it('counts layout changes without pretending to compare them', () => {
		const html = renderChanges([
			createLayoutChangeBody('node:a:presentation'),
			createLayoutChangeBody('node:b:presentation')
		]);

		const text = toText(html);
		expect(text).toContain('The text, images and sources are the same in both versions.');
		expect(text).toContain('They cannot be compared in detail here.');
		expect(text).toContain('Show 2 changes');
		expect(text).toContain('Image position, size or design changed (2×)');
		expect(html).toMatch(/<details class="[^"]*">/);
	});
});
