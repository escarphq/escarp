// SPDX-License-Identifier: AGPL-3.0-only

import { mount, unmount } from 'svelte';
import { afterEach, describe, expect, it } from 'vitest';
import { page } from 'vitest/browser';
import AlphaNotice from './AlphaNotice.svelte';

let mounted: Record<string, unknown> | undefined;

afterEach(async () => {
	if (mounted) await unmount(mounted);
	mounted = undefined;
});

describe('AlphaNotice', () => {
	it('warns about large documents only above the threshold', async () => {
		mounted = mount(AlphaNotice, { target: document.body, props: { elementCount: 1_500 } });
		await expect.element(page.getByText('Public alpha.')).toBeVisible();
		expect(page.getByText(/Editing can become slow/).elements()).toHaveLength(0);
		await unmount(mounted);

		mounted = mount(AlphaNotice, { target: document.body, props: { elementCount: 1_501 } });
		await expect.element(page.getByText(/This document has 1,501 elements/)).toBeVisible();
	});
});
