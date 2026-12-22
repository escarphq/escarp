// SPDX-License-Identifier: AGPL-3.0-only

export function dispatchPaste(target: Element | null, content: Record<string, string>): void {
	const clipboardData = new DataTransfer();
	for (const [type, value] of Object.entries(content)) clipboardData.setData(type, value);
	const event = new ClipboardEvent('paste', { bubbles: true, cancelable: true });
	Object.defineProperty(event, 'clipboardData', { value: clipboardData });
	target?.dispatchEvent(event);
}
