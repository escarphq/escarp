// SPDX-License-Identifier: AGPL-3.0-only

import { mount, unmount } from 'svelte';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { page, userEvent } from 'vitest/browser';
import TextField from './TextField.svelte';

const oncommit = vi.fn();
let mounted: Record<string, unknown> | undefined;

afterEach(() => {
	if (mounted) void unmount(mounted);
	mounted = undefined;
	oncommit.mockReset();
});

describe('multiline text field', () => {
	it('commits on Enter and collapses line breaks to spaces', async () => {
		mounted = mount(TextField, {
			target: document.body,
			props: { label: 'Alternative text', value: '', multiline: true, oncommit }
		});
		const field = page.getByLabelText('Alternative text');
		await field.fill('first\nsecond\tthird');
		await userEvent.keyboard('{Enter}');
		expect(oncommit).toHaveBeenCalledExactlyOnceWith('first second third');
	});
});
