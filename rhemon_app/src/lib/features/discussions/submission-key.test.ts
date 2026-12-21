// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import { SubmissionKey } from './submission-key.ts';

describe('SubmissionKey', () => {
	it('reuses the key while the content stays the same', () => {
		const key = new SubmissionKey();

		const first = key.issue('hello');

		expect(key.issue('hello')).toBe(first);
		expect(first).toMatch(/^[0-9a-f]{8}-[0-9a-f]{4}-7[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/);
	});

	it('issues a new key when the content changes', () => {
		const key = new SubmissionKey();

		expect(key.issue('hello')).not.toBe(key.issue('hello world'));
	});

	it('issues a new key after a successful submission', () => {
		const key = new SubmissionKey();
		const first = key.issue('hello');

		key.reset();

		expect(key.issue('hello')).not.toBe(first);
	});
});
