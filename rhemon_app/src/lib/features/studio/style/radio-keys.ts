// SPDX-License-Identifier: AGPL-3.0-only

const STEPS: Readonly<Record<string, number>> = {
	ArrowRight: 1,
	ArrowDown: 1,
	ArrowLeft: -1,
	ArrowUp: -1
};

export function moveRadioFocus(event: KeyboardEvent & { currentTarget: HTMLElement }) {
	if (!Object.hasOwn(STEPS, event.key) || event.ctrlKey || event.metaKey || event.altKey) return;
	event.preventDefault();
	const radios = [...event.currentTarget.querySelectorAll<HTMLElement>('[role="radio"]')];
	const index = radios.findIndex((radio) => radio === event.target);
	const next = radios.at((index + STEPS[event.key]) % radios.length);
	next?.focus();
	next?.click();
}
