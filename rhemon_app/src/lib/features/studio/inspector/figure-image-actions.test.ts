// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import { fitFrameHeight } from './figure-image-actions.ts';

describe('fitFrameHeight', () => {
	it('gives the frame the height of the visible image plus the space around it', () => {
		const frame = { x: 10, y: 20, width: 400, height: 100, z: 3 };
		expect(fitFrameHeight(frame, 2, 24)).toEqual({ ...frame, height: 224 });
	});

	it('never collapses the frame', () => {
		const frame = { x: 0, y: 0, width: 1, height: 100, z: 0 };
		expect(fitFrameHeight(frame, 1000, 0).height).toBe(1);
	});
});
