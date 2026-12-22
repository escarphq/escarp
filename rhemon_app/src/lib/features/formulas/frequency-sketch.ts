// SPDX-License-Identifier: AGPL-3.0-only

const COUNTER_COUNT = 1 << 16;
const INDEX_MASK = COUNTER_COUNT - 1;
const HASH_COUNT = 4;
const MAX_FREQUENCY = 15;
const HALVING_ADDITIONS = 10 * COUNTER_COUNT;
const HALVING_PERIOD_MS = 10 * 60 * 1000;
const FNV_OFFSET = 0x811c9dc5;
const FNV_PRIME = 0x01000193;
const MIX_FACTOR = 0x45d9f3b;

function hashKey(key: string): number {
	let hash = FNV_OFFSET;
	for (let index = 0; index < key.length; index++) {
		hash = Math.imul(hash ^ key.charCodeAt(index), FNV_PRIME);
	}
	return hash >>> 0;
}

function findCounterIndexes(key: string): number[] {
	const first = hashKey(key);
	const step = Math.imul(first ^ (first >>> 16), MIX_FACTOR) | 1;
	return Array.from(
		{ length: HASH_COUNT },
		(_, round) => (first + Math.imul(round, step)) & INDEX_MASK
	);
}

export class FrequencySketch {
	readonly #counters = new Uint8Array(COUNTER_COUNT);
	#additions = 0;
	#halvedAt = performance.now();

	estimate(key: string): number {
		return this.#findMinimum(findCounterIndexes(key));
	}

	increment(key: string) {
		this.#halveWhenDue();
		const indexes = findCounterIndexes(key);
		const minimum = this.#findMinimum(indexes);
		if (minimum >= MAX_FREQUENCY) return;
		for (const index of indexes) {
			if (this.#counters[index] === minimum) this.#counters[index] = minimum + 1;
		}
		this.#additions++;
	}

	#findMinimum(indexes: readonly number[]): number {
		return Math.min(...indexes.map((index) => this.#counters[index]));
	}

	#halveWhenDue() {
		const now = performance.now();
		if (this.#additions < HALVING_ADDITIONS && now - this.#halvedAt < HALVING_PERIOD_MS) return;
		for (let index = 0; index < COUNTER_COUNT; index++) this.#counters[index] >>= 1;
		this.#additions = Math.floor(this.#additions / 2);
		this.#halvedAt = now;
	}
}
