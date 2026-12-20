// SPDX-License-Identifier: AGPL-3.0-only

const CHANNEL_NAME = 'escarp-studio-documents';
const ACQUIRE_ATTEMPTS = 5;
const ACQUIRE_INTERVAL_MS = 80;
const HANDOVER_TIMEOUT_MS = 6000;
const UNLOCKED_HANDOVER_WAIT_MS = 500;

export interface LeaseHandlers {
	prepareHandover: () => Promise<void>;
	lost: () => void;
}

export interface DocumentLease {
	acquire: (name: string) => Promise<boolean>;
	takeOver: (name: string) => Promise<void>;
	move: (name: string, takeOver: boolean) => Promise<(() => void) | undefined>;
	handle: (handlers: LeaseHandlers) => void;
	release: () => void;
}

interface HandoverRequest {
	type: 'handover';
	name: string;
}

function isHandoverRequest(value: unknown): value is HandoverRequest {
	if (typeof value !== 'object' || value === null) return false;
	const { type, name } = value as Partial<HandoverRequest>;
	return type === 'handover' && typeof name === 'string';
}

function wait(milliseconds: number): Promise<void> {
	return new Promise((resolve) => setTimeout(resolve, milliseconds));
}

function findLockManager(): LockManager | undefined {
	return 'locks' in navigator ? navigator.locks : undefined;
}

export class TabLease implements DocumentLease {
	readonly #channel = new BroadcastChannel(CHANNEL_NAME);
	#name: string | undefined;
	#releaseLock: (() => void) | undefined;
	#handlers: LeaseHandlers | undefined;

	constructor() {
		this.#channel.onmessage = (event: MessageEvent<unknown>) => {
			if (isHandoverRequest(event.data) && event.data.name === this.#name) void this.#handOver();
		};
	}

	handle(handlers: LeaseHandlers) {
		this.#handlers = handlers;
	}

	async acquire(name: string): Promise<boolean> {
		const locks = findLockManager();
		if (!locks) {
			await this.#requestHandover(name, UNLOCKED_HANDOVER_WAIT_MS);
			this.#hold(name, undefined);
			return true;
		}
		for (let attempt = 0; attempt < ACQUIRE_ATTEMPTS; attempt += 1) {
			if (attempt > 0) await wait(ACQUIRE_INTERVAL_MS);
			if (await this.#lock(locks, name, { ifAvailable: true })) return true;
		}
		return false;
	}

	async takeOver(name: string): Promise<void> {
		const locks = findLockManager();
		if (!locks) {
			await this.acquire(name);
			return;
		}
		this.#channel.postMessage({ type: 'handover', name } satisfies HandoverRequest);
		const signal = AbortSignal.timeout(HANDOVER_TIMEOUT_MS);
		if (await this.#lock(locks, name, { signal })) return;
		await this.#lock(locks, name, { steal: true });
	}

	async move(name: string, takeOver: boolean): Promise<(() => void) | undefined> {
		const previousName = this.#name;
		const releasePrevious = this.#releaseLock;
		this.#releaseLock = undefined;
		const moved = takeOver ? (await this.takeOver(name), true) : await this.acquire(name);
		if (moved && this.#name === name) return () => releasePrevious?.();
		if (this.#name === previousName && this.#releaseLock === undefined) {
			this.#releaseLock = releasePrevious;
		} else {
			releasePrevious?.();
		}
		return undefined;
	}

	release() {
		this.#drop();
		this.#channel.close();
	}

	#drop() {
		this.#name = undefined;
		this.#releaseLock?.();
		this.#releaseLock = undefined;
	}

	#hold(name: string, releaseLock: (() => void) | undefined) {
		this.#drop();
		this.#name = name;
		this.#releaseLock = releaseLock;
	}

	async #requestHandover(name: string, patience: number) {
		this.#channel.postMessage({ type: 'handover', name } satisfies HandoverRequest);
		await wait(patience);
	}

	async #handOver() {
		await this.#handlers?.prepareHandover();
		this.#drop();
		this.#handlers?.lost();
	}

	#lock(locks: LockManager, name: string, options: LockOptions): Promise<boolean> {
		return new Promise((resolve) => {
			let granted = false;
			const held = locks.request(`${CHANNEL_NAME}:${name}`, options, (lock) => {
				if (lock === null) return undefined;
				granted = true;
				return new Promise<void>((releaseLock) => {
					this.#hold(name, releaseLock);
					resolve(true);
				});
			});
			held.then(
				() => resolve(false),
				() => {
					resolve(false);
					if (granted && this.#name === name) {
						this.#drop();
						this.#handlers?.lost();
					}
				}
			);
		});
	}
}
