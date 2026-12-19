// SPDX-License-Identifier: AGPL-3.0-only

const UUID_BYTES = 16;
const TIMESTAMP_BYTES = 6;
const RANDOM_BYTES = 10;
const COUNTER_BITS = 12;
const COUNTER_LIMIT = 1 << COUNTER_BITS;
const COUNTER_SEED_MASK = (1 << (COUNTER_BITS - 1)) - 1;
const VERSION_BITS = 0x70;
const VARIANT_BITS = 0x80;
const VARIANT_MASK = 0x3f;
const BYTE_RANGE = 256;
const HEX_GROUP_ENDS = [4, 6, 8, 10];
const VERSION_BYTE = 6;
const COUNTER_LOW_BYTE = 7;
const VARIANT_BYTE = 8;
const RANDOM_TAIL_START = 9;
const RANDOM_TAIL_LENGTH = 7;
const COUNTER_SEED_HIGH = 8;
const COUNTER_SEED_LOW = 9;
const BYTE_MASK = 0xff;
const BYTE_BITS = 8;

export type Clock = () => number;
export type RandomFill = (bytes: Uint8Array<ArrayBuffer>) => void;

function seedCounter(random: Uint8Array): number {
	return ((random[COUNTER_SEED_HIGH] << BYTE_BITS) | random[COUNTER_SEED_LOW]) & COUNTER_SEED_MASK;
}

function fillCryptoRandom(bytes: Uint8Array<ArrayBuffer>) {
	crypto.getRandomValues(bytes);
}

function formatUuid(bytes: Uint8Array): string {
	let formatted = '';
	bytes.forEach((byte, index) => {
		if (HEX_GROUP_ENDS.includes(index)) formatted += '-';
		formatted += byte.toString(16).padStart(2, '0');
	});
	return formatted;
}

function encodeUuidV7(timestamp: number, counter: number, random: Uint8Array): string {
	const bytes = new Uint8Array(UUID_BYTES);
	let remaining = timestamp;
	for (let index = TIMESTAMP_BYTES - 1; index >= 0; index -= 1) {
		bytes[index] = remaining % BYTE_RANGE;
		remaining = Math.floor(remaining / BYTE_RANGE);
	}
	bytes[VERSION_BYTE] = VERSION_BITS | (counter >> BYTE_BITS);
	bytes[COUNTER_LOW_BYTE] = counter & BYTE_MASK;
	bytes[VARIANT_BYTE] = VARIANT_BITS | (random[0] & VARIANT_MASK);
	bytes.set(random.subarray(1, 1 + RANDOM_TAIL_LENGTH), RANDOM_TAIL_START);
	return formatUuid(bytes);
}

export function createUuidV7Generator(
	clock: Clock = Date.now,
	fillRandom: RandomFill = fillCryptoRandom
): () => string {
	let lastTimestamp = -1;
	let counter = 0;

	return () => {
		const random = new Uint8Array(RANDOM_BYTES);
		fillRandom(random);
		let timestamp = Math.max(clock(), lastTimestamp);
		if (timestamp === lastTimestamp) {
			counter += 1;
			if (counter >= COUNTER_LIMIT) {
				timestamp += 1;
				counter = seedCounter(random);
			}
		} else {
			counter = seedCounter(random);
		}
		lastTimestamp = timestamp;
		return encodeUuidV7(timestamp, counter, random);
	};
}

export const generateUuidV7 = createUuidV7Generator();
