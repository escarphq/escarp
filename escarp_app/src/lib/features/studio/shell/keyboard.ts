// SPDX-License-Identifier: AGPL-3.0-only

export function isTextEntry(target: EventTarget | null): boolean {
	return (
		target instanceof HTMLElement &&
		(target.isContentEditable || target.matches('input:not([readonly]), textarea, select'))
	);
}

export function isActivatable(target: EventTarget | null): boolean {
	return (
		target instanceof HTMLElement &&
		target.closest(
			'button, a, input, select, textarea, [role="option"], [role="treeitem"], [role="menuitem"]'
		) !== null
	);
}
