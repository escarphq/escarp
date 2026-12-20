// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import { formatFigureSizes } from './media-sizes.ts';

describe('formatFigureSizes', () => {
	it('sizes flow figures as full width on compact screens and as asides elsewhere', () => {
		expect(formatFigureSizes(undefined, {})).toBe(
			'(min-width: 72rem) 18rem, (min-width: 67rem) 18rem, (min-width: 42rem) 18rem, ' +
				'calc(100vw - 2rem)'
		);
	});

	it('scales framed figures by their share of the canvas', () => {
		const frames = { wide: { x: 0, y: 0, width: 600, height: 400, z: 0 } };
		const layouts = {
			wide: { source: 'wide' as const, width: 1200, height: 2000, paddingBottom: 0 },
			medium: { source: 'wide' as const, width: 1200, height: 2000, paddingBottom: 0 }
		};

		expect(formatFigureSizes(frames, layouts)).toBe(
			'(min-width: 72rem) calc(69rem * 0.5), (min-width: 67rem) calc((100vw - 3rem) * 0.5), ' +
				'(min-width: 42rem) calc((100vw - 3rem) * 0.5), calc(100vw - 2rem)'
		);
	});
});
