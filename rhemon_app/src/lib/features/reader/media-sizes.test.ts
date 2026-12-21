// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import { formatBackgroundSizes, formatFigureSizes } from './media-sizes.ts';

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

	it('enlarges the sizes of cropped figures by the share they draw outside their box', () => {
		const view = { crop: { x: 0, y: 0, width: 0.5, height: 1 }, fit: 'cover' as const, ratio: 2 };
		const frames = { wide: { x: 0, y: 0, width: 600, height: 400, z: 0 } };
		const layouts = {
			wide: { source: 'wide' as const, width: 1200, height: 2000, paddingBottom: 0 }
		};

		expect(formatFigureSizes(undefined, {}, view)).toBe(
			'(min-width: 72rem) calc(18rem * 2), (min-width: 67rem) calc(18rem * 2), ' +
				'(min-width: 42rem) calc(18rem * 2), calc(calc(100vw - 2rem) * 2)'
		);
		expect(formatFigureSizes(frames, layouts, view).split(', ')[0]).toBe(
			'(min-width: 72rem) calc(calc(69rem * 0.5) * 2)'
		);
	});

	it('draws a contained image no larger than its box', () => {
		const view = { crop: undefined, fit: 'contain' as const, ratio: 2 };
		const frames = { wide: { x: 0, y: 0, width: 600, height: 600, z: 0 } };
		const layouts = {
			wide: { source: 'wide' as const, width: 1200, height: 2000, paddingBottom: 0 }
		};

		expect(formatFigureSizes(frames, layouts, view).split(', ')[0]).toBe(
			'(min-width: 72rem) calc(69rem * 0.5)'
		);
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
			'(min-width: 72rem) calc(69rem * 2)'
		);
		expect(formatBackgroundSizes(media, { ...image, fit: 'contain' }, frames, layouts)).toContain(
			'(min-width: 72rem) calc(69rem * 0.5)'
		);
	});
});
