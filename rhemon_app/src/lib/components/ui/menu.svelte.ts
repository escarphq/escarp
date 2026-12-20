// SPDX-License-Identifier: AGPL-3.0-only

import { tick } from 'svelte';
import { afterNavigate } from '$app/navigation';

type FocusTarget = 'initial' | 'last';

export class Menu {
	open = $state(false);
	container = $state<HTMLElement>();
	trigger = $state<HTMLElement>();
	list = $state<HTMLElement>();

	constructor() {
		afterNavigate(() => {
			this.open = false;
		});

		$effect(() => {
			if (!this.open) return;
			const closeOnOutsidePointer = (event: PointerEvent) => {
				if (event.target instanceof Node && this.container?.contains(event.target)) return;
				this.open = false;
			};
			document.addEventListener('pointerdown', closeOnOutsidePointer);
			return () => document.removeEventListener('pointerdown', closeOnOutsidePointer);
		});
	}

	close({ restoreFocus }: { restoreFocus: boolean }): void {
		this.open = false;
		if (restoreFocus) this.trigger?.focus();
	}

	toggle = (): void => {
		if (this.open) this.close({ restoreFocus: false });
		else void this.#openAndFocus('initial');
	};

	handleTriggerKeydown = (event: KeyboardEvent): void => {
		if (event.key === 'ArrowDown') {
			event.preventDefault();
			void this.#openAndFocus('initial');
		} else if (event.key === 'ArrowUp') {
			event.preventDefault();
			void this.#openAndFocus('last');
		} else if (event.key === 'Escape' && this.open) {
			event.preventDefault();
			this.close({ restoreFocus: true });
		}
	};

	handleListKeydown = (event: KeyboardEvent): void => {
		const items = this.#listItems();
		const index = items.findIndex((item) => item === document.activeElement);
		switch (event.key) {
			case 'ArrowDown':
				event.preventDefault();
				items[(index + 1) % items.length]?.focus();
				break;
			case 'ArrowUp':
				event.preventDefault();
				items.at(index <= 0 ? -1 : index - 1)?.focus();
				break;
			case 'Home':
				event.preventDefault();
				items[0]?.focus();
				break;
			case 'End':
				event.preventDefault();
				items.at(-1)?.focus();
				break;
			case 'Escape':
				event.preventDefault();
				this.close({ restoreFocus: true });
				break;
			case 'Tab':
				this.close({ restoreFocus: false });
				break;
		}
	};

	async #openAndFocus(target: FocusTarget): Promise<void> {
		this.open = true;
		await tick();
		const items = this.#listItems();
		const initial = items.find((item) => item.ariaChecked === 'true') ?? items[0];
		(target === 'initial' ? initial : items.at(-1))?.focus();
	}

	#listItems(): HTMLElement[] {
		return Array.from(this.list?.querySelectorAll<HTMLElement>('[role^="menuitem"]') ?? []);
	}
}
