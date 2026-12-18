// SPDX-License-Identifier: AGPL-3.0-only

const NAVIGATION_KEYS: Readonly<Record<string, (index: number, count: number) => number>> = {
	ArrowUp: (index) => index - 1,
	ArrowDown: (index) => index + 1,
	Home: () => 0,
	End: (_index, count) => count - 1
};

export function moveFocusIndex(key: string, index: number, count: number): number | undefined {
	const move = NAVIGATION_KEYS[key];
	if (!move || count === 0) return undefined;
	return Math.min(Math.max(move(index, count), 0), count - 1);
}

export function focusItem(container: HTMLElement | undefined, index: number) {
	container?.querySelectorAll<HTMLElement>('[data-roving-item]')[index]?.focus();
}
