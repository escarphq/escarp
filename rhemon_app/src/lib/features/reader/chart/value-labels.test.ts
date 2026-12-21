// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import { placePointLabels } from './value-labels.ts';

describe('placePointLabels', () => {
	it('moves a label below its point when another line runs above it', () => {
		const labels = placePointLabels([[{ x: 50, y: 40 }], [{ x: 50, y: 46 }]]);

		expect(labels.map(({ series, side }) => [series, side])).toEqual([
			[0, 'above'],
			[1, 'below']
		]);
	});

	it('leaves out a label without a free side', () => {
		const labels = placePointLabels([[{ x: 50, y: 40 }], [{ x: 50, y: 44 }], [{ x: 50, y: 48 }]]);

		expect(labels.map(({ series }) => series)).not.toContain(1);
	});
});
