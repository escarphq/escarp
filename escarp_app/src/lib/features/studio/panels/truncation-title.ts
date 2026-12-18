// SPDX-License-Identifier: AGPL-3.0-only

import type { Attachment } from 'svelte/attachments';

export function truncationTitle(text: string): Attachment<HTMLElement> {
	return (element) => {
		function updateTitle() {
			if (element.scrollWidth > element.clientWidth) element.title = text;
			else element.removeAttribute('title');
		}

		element.addEventListener('pointerenter', updateTitle);
		return () => element.removeEventListener('pointerenter', updateTitle);
	};
}
