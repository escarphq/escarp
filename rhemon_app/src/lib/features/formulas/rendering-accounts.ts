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
	#forgotten: Account = { usedMs: 0, updatedAt: 0 };

	findUsage(source: string): number {
		const now = performance.now();
		return decay(this.#accounts.get(source) ?? this.#forgotten, now);
	}

	isOverdrawn(source: string, limitMs: number): boolean {
		const account = this.#accounts.get(source);
		return account !== undefined && decay(account, performance.now()) >= limitMs;
	}

	charge(source: string, usedMs: number) {
		const now = performance.now();
		const previousMs = this.findUsage(source);
		this.#accounts.delete(source);
		this.#accounts.set(source, { usedMs: previousMs + usedMs, updatedAt: now });
		for (const [oldestSource, oldest] of this.#accounts) {
			if (this.#accounts.size <= MAX_ACCOUNTS) return;
			this.#accounts.delete(oldestSource);
			this.#forgotten = oldest;
		}
	}
}
