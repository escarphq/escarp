// SPDX-License-Identifier: AGPL-3.0-only

export type WriteClipboard = (transfer: DataTransfer) => void;

export function writeWithCopyEvent(write: WriteClipboard): boolean {
	let written = false;
	const handleCopy = (event: ClipboardEvent) => {
		event.preventDefault();
		event.stopImmediatePropagation();
		if (!event.clipboardData) return;
		write(event.clipboardData);
		written = true;
	};
	const allowCopy = (event: Event) => event.preventDefault();
	window.addEventListener('copy', handleCopy, { capture: true });
	window.addEventListener('beforecopy', allowCopy, { capture: true });
	document.execCommand('copy');
	window.removeEventListener('copy', handleCopy, { capture: true });
	window.removeEventListener('beforecopy', allowCopy, { capture: true });
	return written;
}
