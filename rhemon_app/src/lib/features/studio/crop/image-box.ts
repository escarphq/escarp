// SPDX-License-Identifier: AGPL-3.0-only

import { rotatePoint, type Rect } from '../canvas/geometry.ts';

const IMAGE_SELECTOR = 'figure > :first-child';

export function measureImageBox(
	frame: HTMLElement,
	zoom: number,
	rotation: number
): Rect | undefined {
	const image = frame.querySelector<HTMLElement>(IMAGE_SELECTOR);
	if (!image || frame.offsetWidth === 0 || frame.offsetHeight === 0) return undefined;
	const frameBounds = frame.getBoundingClientRect();
	const imageBounds = image.getBoundingClientRect();
	const offset = rotatePoint(
		{
			x:
				(imageBounds.left + imageBounds.width / 2 - frameBounds.left - frameBounds.width / 2) /
				zoom,
			y:
				(imageBounds.top + imageBounds.height / 2 - frameBounds.top - frameBounds.height / 2) / zoom
		},
		-rotation
	);
	return {
		x: 0.5 + offset.x / frame.offsetWidth - image.offsetWidth / (2 * frame.offsetWidth),
		y: 0.5 + offset.y / frame.offsetHeight - image.offsetHeight / (2 * frame.offsetHeight),
		width: image.offsetWidth / frame.offsetWidth,
		height: image.offsetHeight / frame.offsetHeight
	};
}
