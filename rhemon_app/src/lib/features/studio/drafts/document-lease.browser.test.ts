// SPDX-License-Identifier: AGPL-3.0-only

import { afterEach, describe, expect, it } from 'vitest';
import { TabLease } from './document-lease.ts';

const leases: TabLease[] = [];

function openLease(): TabLease {
	const lease = new TabLease();
	lease.handle({ prepareHandover: () => Promise.resolve(), lost: () => {} });
	leases.push(lease);
	return lease;
}

afterEach(() => {
	for (const lease of leases.splice(0)) lease.release();
});

describe('moving a tab lease', () => {
	it('keeps the previous lock until the caller releases it', async () => {
		const moving = openLease();
		expect(await moving.acquire('move-from')).toBe(true);
		const releasePrevious = await moving.move('move-to', false);
		expect(releasePrevious).toBeDefined();

		const other = openLease();
		expect(await other.acquire('move-from')).toBe(false);
		expect(await other.acquire('move-to')).toBe(false);
		releasePrevious?.();
		expect(await other.acquire('move-from')).toBe(true);
	});

	it('keeps the previous lock when the new one is held elsewhere', async () => {
		const holder = openLease();
		expect(await holder.acquire('taken')).toBe(true);
		const moving = openLease();
		expect(await moving.acquire('kept')).toBe(true);

		expect(await moving.move('taken', false)).toBeUndefined();
		expect(await openLease().acquire('kept')).toBe(false);
	});
});
