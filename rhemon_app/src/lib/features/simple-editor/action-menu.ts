// SPDX-License-Identifier: AGPL-3.0-only

import type { Attachment } from 'svelte/attachments';
import type { StudioIcon } from '#lib/features/studio/ui/icon.ts';

export interface ActionMenuEntry {
	id: string;
	label: string;
	icon?: StudioIcon;
	disabled?: boolean;
	reason?: string;
	pressed?: boolean;
	destructive?: boolean;
	run: () => void;
}

const VIEWPORT_MARGIN = 8;

export const keepInViewport: Attachment<HTMLElement> = (element) => {
	const { left, right } = element.getBoundingClientRect();
	const { clientWidth } = document.documentElement;
	const overflow = right - (clientWidth - VIEWPORT_MARGIN);
	const shift = overflow > 0 ? -overflow : Math.max(VIEWPORT_MARGIN - left, 0);
	if (shift !== 0) element.style.translate = `${shift}px`;
	element.scrollIntoView({ block: 'nearest' });
};
