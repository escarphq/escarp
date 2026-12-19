// SPDX-License-Identifier: AGPL-3.0-only

import { tick } from 'svelte';

export async function focusFirstInvalidField(form: HTMLFormElement | undefined): Promise<void> {
	await tick();
	form?.querySelector<HTMLElement>('[aria-invalid="true"]')?.focus();
}

export async function focusElement(getElement: () => HTMLElement | undefined): Promise<void> {
	await tick();
	getElement()?.focus();
}
