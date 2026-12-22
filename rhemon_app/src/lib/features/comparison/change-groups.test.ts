// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import {
	createChangeBody,
	createComparisonBody,
	createLayoutChangeBody,
	createSourceChangeBody
} from '#lib/testing/comparison-fixtures.ts';
import { readComparison } from './api.ts';
import { groupChanges, listShownElements } from './change-groups.ts';

function group(...changes: unknown[]) {
	const comparison = readComparison(createComparisonBody(changes));
	if (!comparison) throw new Error('The comparison is invalid');
	return groupChanges(comparison.changes);
}

describe('groupChanges', () => {
	it('groups neighbouring changes by section in the given order', () => {
		const { sections } = group(
			createChangeBody({ id: 'a', target_id: 'a', section: null }),
			createChangeBody({ id: 'b', target_id: 'b' }),
			createChangeBody({ id: 'c', target_id: 'c' })
		);

		expect(sections.map(({ section }) => section?.title)).toEqual([undefined, 'Geology']);
		expect(sections[1].elements.map(({ key }) => key)).toEqual(['b', 'c']);
	});

	it('joins the changes of one element', () => {
		const { sections } = group(
			createChangeBody({ id: 'a:structure', aspect: 'structure', action: 'moved', text: null }),
			createChangeBody({ id: 'a:content' })
		);

		expect(sections[0].elements).toHaveLength(1);
		expect(sections[0].elements[0].changes.map(({ id }) => id)).toEqual([
			'a:structure',
			'a:content'
		]);
	});

	it('states a new section at its own heading', () => {
		const { sections } = group(
			createChangeBody({
				id: 'section',
				target_id: 'geology',
				node_type: 'section',
				aspect: 'node',
				action: 'added',
				section: null
			}),
			createChangeBody({ id: 'heading', target_id: 'heading', node_type: 'heading' })
		);

		expect(sections).toHaveLength(1);
		expect(sections[0]).toMatchObject({
			section: { nodeId: 'geology' },
			sectionChange: { action: 'added' }
		});
	});

	it.each([
		['added', 0],
		['removed', 1]
	])('names the heading of a new section once, heading %s', (action, shownHeadings) => {
		const { sections } = group(
			createChangeBody({
				id: 'section',
				target_id: 'geology',
				node_type: 'section',
				aspect: 'node',
				action: 'added',
				section: null
			}),
			createChangeBody({
				id: 'heading',
				target_id: 'heading',
				node_type: 'heading',
				aspect: 'node',
				action
			}),
			createChangeBody({ id: 'text' })
		);

		expect(sections[0].elements).toHaveLength(2);
		expect(
			listShownElements(sections[0]).filter(({ nodeType }) => nodeType === 'heading')
		).toHaveLength(shownHeadings);
	});

	it('separates layout, unknown elements and sources from the content', () => {
		const { sections, sources, layout } = group(
			createLayoutChangeBody('node:a:presentation'),
			createLayoutChangeBody('node:b:presentation'),
			createChangeBody({ id: 'c', node_type: 'hologram', aspect: 'node', action: 'added' }),
			createChangeBody({ id: 'd', node_type: 'text', aspect: 'unknown' }),
			createChangeBody({ id: 'e', node_type: 'path' }),
			createChangeBody({ id: 'document', target: 'document', target_id: null, node_type: null }),
			createSourceChangeBody()
		);

		expect(sections).toEqual([]);
		expect(sources.map(({ id }) => id)).toEqual(['source:atlas']);
		expect(layout.map(({ count }) => count)).toEqual([2, 1, 1, 1, 1]);
	});
});
