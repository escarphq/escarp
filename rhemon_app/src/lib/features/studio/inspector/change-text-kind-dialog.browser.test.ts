// SPDX-License-Identifier: AGPL-3.0-only

import { mount, unmount } from 'svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { page } from 'vitest/browser';
import { ADA, failWith, FakeDraftServer } from '../drafts/fake-services.ts';
import {
	PublishedTextKind,
	type PublishedTextKindOptions
} from '../session/published-text-kind.svelte.ts';
import ChangeTextKindDialog from './ChangeTextKindDialog.svelte';

const ARTICLE = { id: 'article-1', title: 'Berlin', textKind: 'article' } as const;

const changeTextKind = vi.fn<PublishedTextKindOptions['changeTextKind']>();
const onclose = vi.fn();
const textKind = page.getByRole('combobox');
const submit = page.getByRole('button', { name: 'Change to Essay' });

let mounted: Record<string, unknown> | undefined;

beforeEach(() => {
	changeTextKind.mockReset().mockResolvedValue({ ok: true, textKind: 'essay' });
	onclose.mockReset();
	mounted = mount(ChangeTextKindDialog, {
		target: document.body,
		props: {
			published: new PublishedTextKind({
				article: ARTICLE,
				loadCredentials: new FakeDraftServer().loadCredentials,
				readAccount: () => ADA,
				changeTextKind
			}),
			onclose
		}
	});
});

afterEach(async () => {
	if (mounted) await unmount(mounted);
	mounted = undefined;
});

describe('changing the text type of a published article', () => {
	it('offers no change until another text type is chosen', async () => {
		await expect
			.element(page.getByRole('button', { name: 'Change text type', exact: true }))
			.toBeDisabled();
		await textKind.selectOptions('essay');
		await expect.element(page.getByText('From Article to Essay.')).toBeVisible();
	});

	it('sends the change and closes', async () => {
		await textKind.selectOptions('essay');
		await submit.click();
		await vi.waitFor(() => expect(onclose).toHaveBeenCalled());
		expect(changeTextKind).toHaveBeenCalledExactlyOnceWith(expect.anything(), 'article-1', {
			textKind: 'essay',
			expectedKind: 'article'
		});
	});

	it('names the current text type after a conflict and allows another try', async () => {
		changeTextKind.mockResolvedValueOnce({
			ok: false,
			failure: failWith(409, 'text_kind_conflict', { current: 'fiction' })
		});
		await textKind.selectOptions('essay');
		await submit.click();
		await expect.element(page.getByRole('alert')).toMatchTextContent(/changed to Fiction/);
		expect(onclose).not.toHaveBeenCalled();
		await expect.element(page.getByText('From Fiction to Essay.')).toBeVisible();
		await submit.click();
		await vi.waitFor(() => expect(onclose).toHaveBeenCalled());
		expect(changeTextKind).toHaveBeenLastCalledWith(expect.anything(), 'article-1', {
			textKind: 'essay',
			expectedKind: 'fiction'
		});
	});
});
