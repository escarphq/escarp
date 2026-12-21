// SPDX-License-Identifier: AGPL-3.0-only

import { createContext } from 'svelte';
import { loadUnreadCount } from './api.ts';
import { formatUnreadCount } from './wording.ts';

const HTTP_NOT_FOUND = 404;
const MIN_REFRESH_INTERVAL_MS = 60_000;

export class UnreadNotifications {
	count = $state<string | null>(null);
	available = $state(false);
	#accountId: string | null = null;
	#requests = 0;
	#requestedAt = 0;

	follow(accountId: string | null): void {
		if (accountId === this.#accountId) return;
		this.#accountId = accountId;
		this.#requests += 1;
		this.count = null;
		this.available = false;
		void this.refresh();
	}

	refreshAfterNavigation(): void {
		if (!this.available || Date.now() - this.#requestedAt < MIN_REFRESH_INTERVAL_MS) return;
		void this.refresh();
	}

	async refresh(): Promise<void> {
		if (this.#accountId === null) return;
		this.#requests += 1;
		const request = this.#requests;
		this.#requestedAt = Date.now();
		const result = await loadUnreadCount();
		if (request !== this.#requests) return;
		if (result.ok) {
			this.available = true;
			this.count = result.value.unread > 0 ? formatUnreadCount(result.value) : null;
			return;
		}
		const { failure } = result;
		if (failure.kind === 'error' && failure.status === HTTP_NOT_FOUND) {
			this.count = null;
			this.available = false;
			return;
		}
		this.available = true;
		console.error('The unread notifications could not be counted.', failure);
	}
}

export const [getUnreadNotifications, setUnreadNotifications] =
	createContext<UnreadNotifications>();
