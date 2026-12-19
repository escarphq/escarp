// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it, vi } from 'vitest';
import { focusElement } from './focus.ts';

describe('focusElement', () => {
	it('focuses an element that is rendered after the call', async () => {
		const focus = vi.fn();
		const rendered: HTMLElement[] = [];

		const focused = focusElement(() => rendered[0]);
		rendered.push({ focus } as unknown as HTMLElement);
		await focused;

		expect(focus).toHaveBeenCalledOnce();
	});
});
