// SPDX-License-Identifier: AGPL-3.0-only

const INPUTS_WITHOUT_TEXT: ReadonlySet<string> = new Set([
	'button',
	'checkbox',
	'color',
	'file',
	'radio',
	'range',
	'reset',
	'submit'
]);

export function isTextEntry(target: EventTarget | null): boolean {
	return (
		target instanceof HTMLElement &&
		(target.isContentEditable || target.matches('input:not([readonly]), textarea, select'))
	);
}

export function isTextField(target: EventTarget | null): boolean {
	if (target instanceof HTMLInputElement) return !INPUTS_WITHOUT_TEXT.has(target.type);
	return target instanceof HTMLElement && (target.isContentEditable || target.matches('textarea'));
}

export function isActivatable(target: EventTarget | null): boolean {
	return (
		target instanceof HTMLElement &&
		target.closest(
			'button, a, input, select, textarea, [role="option"], [role="treeitem"], [role="menuitem"]'
		) !== null
	);
}
