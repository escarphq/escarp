// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import type { DocumentNode } from '#lib/features/documents/types.ts';
import { canPerform, describeNode, isLocked, resolveElement } from './registry.ts';

describe('element registry', () => {
	it('lets the canvas transform placeable elements but not delete headings', () => {
		const heading: DocumentNode = { type: 'heading', content: [{ type: 'text', text: 'Granite' }] };
		const shape: DocumentNode = { type: 'shape', shape: 'ellipse', fill: '#000000' };

		expect(canPerform(heading, 'canvas', 'move')).toBe(true);
		expect(canPerform(heading, 'canvas', 'delete')).toBe(false);
		expect(canPerform(shape, 'canvas', 'delete')).toBe(true);
		expect(canPerform(shape, 'simple', 'editContent')).toBe(false);
	});

	it('shows unknown node types as locked placeholders', () => {
		const timeline: DocumentNode = { type: 'timeline', events: [] };

		expect(resolveElement(timeline).label).toBe('Unknown element');
		expect(isLocked(timeline, 'canvas')).toBe(true);
		expect(isLocked(timeline, 'simple')).toBe(true);
		expect(describeNode(timeline)).toBe('timeline');
	});

	it('describes elements by their content', () => {
		const text: DocumentNode = {
			type: 'text',
			blocks: [
				{
					id: 'a',
					type: 'paragraph',
					content: [
						{
							type: 'text',
							text: 'Granite is a coarse-grained intrusive igneous rock composed mainly of quartz.'
						}
					]
				}
			]
		};

		expect(describeNode(text)).toBe('Granite is a coarse-grained intrusive igneous ro…');
		expect(describeNode({ type: 'figure', media: 'm', alt: '' })).toBe('Figure');
		expect(describeNode({ type: 'shape', shape: 'rectangle', fill: '#000000' })).toBe('Rectangle');
	});
});
