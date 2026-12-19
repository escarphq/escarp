// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import {
	addGuide,
	applyGuideDraft,
	listRestingGuides,
	guideAxisForRuler,
	isOverRuler,
	moveGuide,
	readGuidePosition,
	removeGuide
} from './guides.ts';

describe('guides', () => {
	it('creates horizontal guides from the top ruler and vertical guides from the left ruler', () => {
		expect(guideAxisForRuler('x')).toBe('y');
		expect(guideAxisForRuler('y')).toBe('x');
	});

	it('reads whole design pixels along the guide axis', () => {
		expect(readGuidePosition('x', { x: 120.6, y: 4 })).toBe(121);
		expect(readGuidePosition('y', { x: 120.6, y: -3.4 })).toBe(-3);
	});

	it('detects a pointer that returned onto the ruler', () => {
		expect(isOverRuler('x', { x: -2, y: 300 })).toBe(true);
		expect(isOverRuler('x', { x: 2, y: -300 })).toBe(false);
		expect(isOverRuler('y', { x: 400, y: -1 })).toBe(true);
	});

	it('adds, moves and removes guides with stable ids', () => {
		const first = addGuide([], 'x', 100);
		const second = addGuide(first, 'y', 40);
		expect(second).toEqual([
			{ id: 1, axis: 'x', position: 100 },
			{ id: 2, axis: 'y', position: 40 }
		]);
		const moved = moveGuide(second, 1, 160);
		expect(moved[0]).toEqual({ id: 1, axis: 'x', position: 160 });
		expect(moved[1]).toBe(second[1]);
		const removed = removeGuide(moved, 1);
		expect(removed).toEqual([{ id: 2, axis: 'y', position: 40 }]);
		expect(addGuide(removed, 'x', 0).at(-1)?.id).toBe(3);
	});

	describe('applyGuideDraft', () => {
		const guides = [
			{ id: 1, axis: 'x', position: 100 },
			{ id: 2, axis: 'y', position: 40 }
		] as const;

		it('adds a new guide unless it was dropped on the ruler', () => {
			const draft = { id: undefined, axis: 'y', position: 300, discarding: false } as const;
			expect(applyGuideDraft(guides, draft).at(-1)).toEqual({ id: 3, axis: 'y', position: 300 });
			expect(applyGuideDraft(guides, { ...draft, discarding: true })).toBe(guides);
		});

		it('moves an existing guide or removes it when dropped on the ruler', () => {
			const draft = { id: 1, axis: 'x', position: 260, discarding: false } as const;
			expect(applyGuideDraft(guides, draft)[0]).toEqual({ id: 1, axis: 'x', position: 260 });
			expect(applyGuideDraft(guides, { ...draft, discarding: true })).toEqual([guides[1]]);
		});

		it('previews a drag without changing the stored guides, so cancelling restores them', () => {
			const moving = { id: 1, axis: 'x', position: 260, discarding: false } as const;
			const creating = { ...moving, id: undefined };
			expect(listRestingGuides(guides, moving)).toEqual([guides[1]]);
			expect(listRestingGuides(guides, creating)).toBe(guides);
			expect(listRestingGuides(guides, undefined)).toBe(guides);
			expect(guides).toEqual([
				{ id: 1, axis: 'x', position: 100 },
				{ id: 2, axis: 'y', position: 40 }
			]);
		});
	});
});
