// SPDX-License-Identifier: AGPL-3.0-only

import type { Attachment } from 'svelte/attachments';

const VISIBLE_HEIGHT = '--dialog-visible-height';
const VISIBLE_OFFSET = '--dialog-visible-offset';
const SCALE_TOLERANCE = 0.01;

export const keepAboveKeyboard: Attachment<HTMLElement> = (element) => {
	const viewport = window.visualViewport;
	if (!viewport) return;

	function fit(this: VisualViewport) {
		if (Math.abs(this.scale - 1) > SCALE_TOLERANCE) {
			element.style.removeProperty(VISIBLE_HEIGHT);
			element.style.removeProperty(VISIBLE_OFFSET);
			return;
		}
		element.style.setProperty(VISIBLE_HEIGHT, `${this.height}px`);
		element.style.setProperty(VISIBLE_OFFSET, `${this.offsetTop}px`);
	}

	fit.call(viewport);
	viewport.addEventListener('resize', fit);
	viewport.addEventListener('scroll', fit);
	return () => {
		viewport.removeEventListener('resize', fit);
		viewport.removeEventListener('scroll', fit);
	};
};
