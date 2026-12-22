// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import { CLASSIC_FIGURE_SIZES, formatBackgroundSizes, formatFigureSizes } from './media-sizes.ts';

describe('CLASSIC_FIGURE_SIZES', () => {
	it('starts with the widest viewport and ends with the full text width', () => {
		expect(CLASSIC_FIGURE_SIZES).toMatch(/^\(min-width: 84rem\) .*, calc\(100vw - 2rem\)$/);
	});
});

describe('formatFigureSizes', () => {
	it('sizes flow figures as full width on compact screens and as asides elsewhere', () => {
		expect(formatFigureSizes(undefined, {})).toBe(
			'(min-width: 96rem) 18rem, (min-width: 84rem) 18rem, (min-width: 67rem) 18rem, ' +
				'(min-width: 42rem) 18rem, calc(100vw - 2rem)'
		);
	});

	it('scales framed figures by their share of the canvas', () => {
		const frames = { wide: { x: 0, y: 0, width: 600, height: 400, z: 0 } };
		const layouts = {
			wide: { source: 'wide' as const, width: 1200, height: 2000, paddingBottom: 0 },
			medium: { source: 'wide' as const, width: 1200, height: 2000, paddingBottom: 0 }
		};

		expect(formatFigureSizes(frames, layouts)).toBe(
			'(min-width: 96rem) calc(max(81rem, min(1200px, 100vw - 3rem)) * 0.5), ' +
				'(min-width: 84rem) calc(81rem * 0.5), ' +
				'(min-width: 67rem) calc((100vw - 3rem) * 0.5), ' +
				'(min-width: 42rem) calc((100vw - 3rem) * 0.5), calc(100vw - 2rem)'
		);
	});

	it('enlarges the sizes of cropped figures by the share they draw outside their box', () => {
		const view = { crop: { x: 0, y: 0, width: 0.5, height: 1 }, fit: 'cover' as const, ratio: 2 };
		const frames = { wide: { x: 0, y: 0, width: 600, height: 400, z: 0 } };
		const layouts = {
			wide: { source: 'wide' as const, width: 1200, height: 2000, paddingBottom: 0 }
		};

		expect(formatFigureSizes(undefined, {}, view)).toBe(
			'(min-width: 96rem) calc(18rem * 2), (min-width: 84rem) calc(18rem * 2), ' +
				'(min-width: 67rem) calc(18rem * 2), ' +
				'(min-width: 42rem) calc(18rem * 2), calc(calc(100vw - 2rem) * 2)'
		);
		expect(
			formatFigureSizes(frames, layouts, view).startsWith(
				'(min-width: 96rem) calc(calc(max(81rem, min(1200px, 100vw - 3rem)) * 0.5) * 2)'
			)
		).toBe(true);
	});

	it('draws a contained image no larger than its box', () => {
		const view = { crop: undefined, fit: 'contain' as const, ratio: 2 };
		const frames = { wide: { x: 0, y: 0, width: 600, height: 600, z: 0 } };
		const layouts = {
			wide: { source: 'wide' as const, width: 1200, height: 2000, paddingBottom: 0 }
		};

		expect(
			formatFigureSizes(frames, layouts, view).startsWith(
				'(min-width: 96rem) calc(max(81rem, min(1200px, 100vw - 3rem)) * 0.5)'
			)
		).toBe(true);
	});
});

describe('formatBackgroundSizes', () => {
	const image = { media: 'a', x: 0.5, y: 0.5, scale: 1, opacity: 1 };
	const media = { src: '/a', width: 1600, height: 400 };

	it('asks for the part of an image that a covered frame cuts off', () => {
		const frames = { wide: { x: 0, y: 0, width: 600, height: 600, z: 0 } };
		const layouts = {
			wide: { source: 'wide' as const, width: 1200, height: 2000, paddingBottom: 0 }
		};

		expect(formatBackgroundSizes(media, { ...image, fit: 'cover' }, frames, layouts)).toContain(
			'(min-width: 84rem) calc(81rem * 2)'
		);
		expect(formatBackgroundSizes(media, { ...image, fit: 'contain' }, frames, layouts)).toContain(
			'(min-width: 84rem) calc(81rem * 0.5)'
		);
	});
});
