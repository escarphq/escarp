// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it, vi } from 'vitest';
import {
	createChangeBody,
	createComparisonBody,
	EDIT_REVISION_ID,
	PARENT_REVISION_ID
} from '#lib/testing/comparison-fixtures.ts';
import { loadComparedVersions, readComparison } from './api.ts';

describe('readComparison', () => {
	it('reads both versions, the article and the changes', () => {
		const comparison = readComparison(createComparisonBody([createChangeBody()]));

		expect(comparison).toMatchObject({
			article: { slug: 'granite', language: 'en', title: 'Granite' },
			from: { id: PARENT_REVISION_ID },
			to: { id: EDIT_REVISION_ID, parentId: PARENT_REVISION_ID },
			changes: [
				{
					id: 'node:text:content',
					targetId: 'text',
					aspect: 'content',
					section: { nodeId: 'geology', title: 'Geology' }
				}
			],
			truncated: false
		});
		expect(comparison?.changes[0].text?.[1]).toEqual({
			operation: 'delete',
			kind: 'text',
			text: 'soft'
		});
	});

	it('accepts the first version without a predecessor', () => {
		expect(readComparison(createComparisonBody([], { from: null }))?.from).toBeNull();
	});

	it('keeps changes of unknown kinds without claiming what they are', () => {
		const comparison = readComparison(
			createComparisonBody([
				createChangeBody({ target: 'dataset', aspect: 'animation', action: 'inverted' })
			])
		);

		expect(comparison?.changes[0]).toMatchObject({
			target: 'document',
			aspect: 'unknown',
			action: 'changed'
		});
	});

	it('reads citations, formulas and removed passages between words', () => {
		const text = [
			{ operation: 'insert', kind: 'citation', sources: ['atlas', 7], locator: 'p. 4' },
			{ operation: 'delete', kind: 'math', tex: 'V - E + F', alt: 'V minus E plus F' },
			{ operation: 'equal', kind: 'redaction' }
		];

		expect(
			readComparison(createComparisonBody([createChangeBody({ text })]))?.changes[0].text
		).toEqual([
			{ operation: 'insert', kind: 'citation', sources: ['atlas'], locator: 'p. 4' },
			{ operation: 'delete', kind: 'math', tex: 'V - E + F', alt: 'V minus E plus F' },
			{ operation: 'equal', kind: 'redaction' }
		]);
	});

	it.each([
		['operation', { operation: 'replace', kind: 'text', text: 'hard' }],
		['kind', { operation: 'insert', kind: 'formula', text: 'hard' }]
	])('discards a text comparison with an unknown %s instead of misreading it', (_, segment) => {
		const text = [segment];

		expect(
			readComparison(createComparisonBody([createChangeBody({ text })]))?.changes[0].text
		).toBeNull();
	});

	it.each([
		['no object', null],
		['a missing article', createComparisonBody([], { article: undefined })],
		[
			'an invalid slug',
			createComparisonBody([], { article: { id: 'a', slug: '../x', title: '' } })
		],
		['a broken older version', createComparisonBody([], { from: { id: 'x' } })],
		['a missing newer version', createComparisonBody([], { to: null })],
		['a change without an id', createComparisonBody([createChangeBody({ id: undefined })])],
		['no statement about completeness', createComparisonBody([], { truncated: undefined })]
	])('rejects %s', (_, body) => {
		expect(readComparison(body)).toBeNull();
	});
});

describe('loadComparedVersions', () => {
	it('requests both versions of the article', async () => {
		const fetch = vi.fn(() => Promise.resolve(Response.json(createComparisonBody([]))));

		await loadComparedVersions(fetch, 'en:granite', {
			from: PARENT_REVISION_ID,
			to: EDIT_REVISION_ID
		});

		expect(fetch).toHaveBeenCalledWith(
			`/api/v1/articles/en%3Agranite/comparison?from=${PARENT_REVISION_ID}&to=${EDIT_REVISION_ID}`,
			expect.objectContaining({ credentials: 'omit' })
		);
	});

	it('shows no changes when the same version is chosen twice', async () => {
		const fetch = vi.fn(() =>
			Promise.resolve(Response.json(createComparisonBody([createChangeBody()])))
		);

		const loaded = await loadComparedVersions(fetch, 'en:granite', {
			from: EDIT_REVISION_ID,
			to: EDIT_REVISION_ID
		});

		expect(loaded).toMatchObject({
			ok: true,
			value: { from: { id: EDIT_REVISION_ID }, to: { id: EDIT_REVISION_ID }, changes: [] }
		});
	});
});
