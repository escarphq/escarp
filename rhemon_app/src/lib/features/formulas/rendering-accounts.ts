// SPDX-License-Identifier: AGPL-3.0-only

const MAX_ACCOUNTS = 1000;
const HALF_LIFE_MS = 60_000;

interface Account {
	usedMs: number;
	updatedAt: number;
}

function decay({ usedMs, updatedAt }: Account, now: number): number {
	return usedMs * 0.5 ** ((now - updatedAt) / HALF_LIFE_MS);
}

export class RenderingAccounts {
	readonly #accounts = new Map<string, Account>();

	findUsage(source: string): number {
		const account = this.#accounts.get(source);
		return account ? decay(account, performance.now()) : 0;
	}

	charge(source: string, usedMs: number) {
		const now = performance.now();
		const account = this.#accounts.get(source);
		const previousMs = account ? decay(account, now) : 0;
		this.#accounts.delete(source);
		this.#accounts.set(source, { usedMs: previousMs + usedMs, updatedAt: now });
		for (const oldestSource of this.#accounts.keys()) {
			if (this.#accounts.size <= MAX_ACCOUNTS) return;
			this.#accounts.delete(oldestSource);
		}
	}
}
