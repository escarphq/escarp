// SPDX-License-Identifier: AGPL-3.0-only

import { afterEach, describe, expect, it } from 'vitest';
import { selectReadCredentials } from './client.ts';

afterEach(() => {
	delete document.documentElement.dataset.instanceAccess;
});

describe('selectReadCredentials', () => {
	it('keeps public reads free of cookies', () => {
		document.documentElement.dataset.instanceAccess = 'public';

		expect(selectReadCredentials()).toBe('omit');
	});

	it.each(['private', 'unknown'])('sends the session while access is %s', (access) => {
		document.documentElement.dataset.instanceAccess = access;

		expect(selectReadCredentials()).toBe('same-origin');
	});
});
