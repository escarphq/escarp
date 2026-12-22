// SPDX-License-Identifier: AGPL-3.0-only

import Circle from '@lucide/svelte/icons/circle';
import Pilcrow from '@lucide/svelte/icons/pilcrow';
import Shapes from '@lucide/svelte/icons/shapes';
import Square from '@lucide/svelte/icons/square';
import { describe, expect, it } from 'vitest';
import type { DocumentNode } from '#lib/features/documents/types.ts';
import {
	canPerform,
	describeNode,
	isUneditable,
	resolveElement,
	resolveElementIcon
} from './registry.ts';

describe('element registry', () => {
	it('lets the canvas transform placeable elements but not delete headings', () => {
		const heading: DocumentNode = { type: 'heading', content: [{ type: 'text', text: 'Granite' }] };
		const shape: DocumentNode = { type: 'shape', shape: 'ellipse', fill: '#000000' };

		expect(canPerform(heading, 'canvas', 'move')).toBe(true);
		expect(canPerform(heading, 'canvas', 'delete')).toBe(false);
		expect(canPerform(shape, 'canvas', 'delete')).toBe(true);
		expect(canPerform(shape, 'simple', 'editContent')).toBe(false);
	});

	it('lets markers be moved and deleted but never edited', () => {
		const removed: DocumentNode = { type: 'redacted' };

		expect(resolveElement(removed).label).toBe('Removed content');
		expect(describeNode(removed)).toBe('Removed content');
		for (const action of ['select', 'move', 'resize', 'rotate', 'delete'] as const) {
			expect(canPerform(removed, 'canvas', action)).toBe(true);
		}
		expect(canPerform(removed, 'canvas', 'editText')).toBe(false);
		expect(canPerform(removed, 'simple', 'editContent')).toBe(false);
		expect(canPerform(removed, 'simple', 'delete')).toBe(true);
	});

	it('shows unknown node types as uneditable placeholders', () => {
		const timeline: DocumentNode = { type: 'timeline', events: [] };

		expect(resolveElement(timeline).label).toBe('Unknown element');
		expect(isUneditable(timeline, 'canvas')).toBe(true);
		expect(isUneditable(timeline, 'simple')).toBe(true);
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

	it('resolves shape icons per kind and falls back to the generic shapes icon', () => {
		const shape = (kind: string): DocumentNode => ({ type: 'shape', shape: kind, fill: '#000000' });

		expect(resolveElementIcon(shape('rectangle'))).toBe(Square);
		expect(resolveElementIcon(shape('ellipse'))).toBe(Circle);
		expect(resolveElementIcon(shape('blob'))).toBe(Shapes);
		expect(resolveElementIcon({ type: 'text', blocks: [] })).toBe(Pilcrow);
	});
});
