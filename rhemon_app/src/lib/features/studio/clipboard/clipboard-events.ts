// SPDX-License-Identifier: AGPL-3.0-only

import { isTextField } from '../shell/keyboard.ts';
import type { StudioSession } from '../session/studio-session.svelte.ts';
import { CLIPBOARD_TYPE } from './clipboard-format.ts';
import type { ElementClipboard } from './element-clipboard.svelte.ts';
import type { WriteClipboard } from './copy-event.ts';

function isForElements(event: Event, clipboard: ElementClipboard): boolean {
	return (
		!event.defaultPrevented &&
		!clipboard.busy &&
		!isTextField(event.target) &&
		document.querySelector('dialog[open]') === null
	);
}

function writeTo(event: ClipboardEvent) {
	return (write: WriteClipboard): boolean => {
		event.preventDefault();
		if (!event.clipboardData) return false;
		write(event.clipboardData);
		return true;
	};
}

export function listenForClipboardEvents({ clipboard, editor }: StudioSession): () => void {
	const listeners = new AbortController();
	const { signal } = listeners;
	const allowEvent = (event: Event) => {
		if (isForElements(event, clipboard)) event.preventDefault();
	};
	for (const type of ['beforecopy', 'beforecut', 'beforepaste']) {
		window.addEventListener(type, allowEvent, { signal });
	}
	window.addEventListener(
		'copy',
		(event) => {
			if (!isForElements(event, clipboard) || editor.selectedIds.length === 0) return;
			event.preventDefault();
			clipboard.copy(writeTo(event));
		},
		{ signal }
	);
	window.addEventListener(
		'cut',
		(event) => {
			if (!isForElements(event, clipboard) || editor.selectedIds.length === 0) return;
			event.preventDefault();
			clipboard.cut(writeTo(event));
		},
		{ signal }
	);
	window.addEventListener(
		'paste',
		(event) => {
			if (!isForElements(event, clipboard)) return;
			event.preventDefault();
			clipboard.paste(event.clipboardData?.getData(CLIPBOARD_TYPE));
		},
		{ signal }
	);
	return () => listeners.abort();
}
