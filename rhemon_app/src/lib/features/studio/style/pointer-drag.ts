// SPDX-License-Identifier: AGPL-3.0-only

import type { Point } from '../canvas/geometry.ts';

interface PointerDrag {
	onmove: (share: Point, event: PointerEvent) => void;
	onend: () => void;
	oncancel: () => void;
}

export function readPointerShare(event: PointerEvent, element: HTMLElement): Point {
	const { left, top, width, height } = element.getBoundingClientRect();
	return { x: (event.clientX - left) / width, y: (event.clientY - top) / height };
}

export function trackPointerDrag(
	start: PointerEvent,
	element: HTMLElement,
	{ onmove, onend, oncancel }: PointerDrag
) {
	const listeners = new AbortController();
	const { signal } = listeners;
	const { pointerId } = start;

	function finish(complete: () => void) {
		if (signal.aborted) return;
		listeners.abort();
		complete();
	}

	element.setPointerCapture(pointerId);
	element.addEventListener(
		'pointermove',
		(event) => {
			if (event.pointerId === pointerId) onmove(readPointerShare(event, element), event);
		},
		{ signal }
	);
	element.addEventListener('pointerup', () => finish(onend), { signal });
	element.addEventListener('pointercancel', () => finish(oncancel), { signal });
	element.addEventListener('lostpointercapture', () => finish(onend), { signal });
	window.addEventListener(
		'keydown',
		(event) => {
			if (event.key !== 'Escape') return;
			event.preventDefault();
			event.stopPropagation();
			finish(oncancel);
		},
		{ signal, capture: true }
	);
}
