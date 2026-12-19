// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import { createUuidV7Generator, generateUuidV7 } from './ids.ts';

const UUID_V7_PATTERN = /^[0-9a-f]{8}-[0-9a-f]{4}-7[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/;

function fillWith(byte: number) {
	return (bytes: Uint8Array) => bytes.fill(byte);
}

describe('generateUuidV7', () => {
	it('produces canonical lowercase version 7 identifiers', () => {
		for (let attempt = 0; attempt < 100; attempt += 1) {
			expect(generateUuidV7()).toMatch(UUID_V7_PATTERN);
		}
	});

	it('encodes the timestamp in the first 48 bits', () => {
		const generate = createUuidV7Generator(() => 0x0123456789ab, fillWith(0));

		expect(generate()).toBe('01234567-89ab-7000-8000-000000000000');
	});

	it('sorts identifiers by creation time', () => {
		let now = 1_700_000_000_000;
		const generate = createUuidV7Generator(() => now, fillWith(0xff));
		const ids: string[] = [];
		for (let step = 0; step < 5; step += 1) {
			ids.push(generate());
			now += 1;
		}

		expect([...ids].sort()).toEqual(ids);
	});

	it('stays monotonic within one millisecond and when the clock moves backwards', () => {
		let now = 1_700_000_000_000;
		const generate = createUuidV7Generator(() => now, fillWith(0xff));
		const ids = [generate(), generate(), generate()];
		now -= 10;
		ids.push(generate());

		expect(new Set(ids).size).toBe(ids.length);
		expect([...ids].sort()).toEqual(ids);
	});

	it('advances the timestamp when the counter is exhausted', () => {
		const generate = createUuidV7Generator(() => 1_700_000_000_000, fillWith(0xff));
		const ids = Array.from({ length: 4096 }, () => generate());

		expect(new Set(ids).size).toBe(ids.length);
		expect([...ids].sort()).toEqual(ids);
		ids.forEach((id) => expect(id).toMatch(UUID_V7_PATTERN));
	});
});
