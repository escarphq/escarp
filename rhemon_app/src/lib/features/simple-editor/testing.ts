// SPDX-License-Identifier: AGPL-3.0-only

import { expect, vi } from 'vitest';
import type { PublishedArticle } from '#lib/features/articles/api.ts';
import type { ArticleDocument } from '#lib/features/documents/types.ts';
import {
	FakeDraftServer,
	FakeLeases,
	FakeLocalDrafts
} from '#lib/features/studio/drafts/fake-services.ts';
import { openDocument, type StudioTarget } from '#lib/features/studio/drafts/open-document.ts';
import { FakeMediaServer } from '#lib/features/studio/media/fake-media.ts';
import Studio from '#lib/features/studio/Studio.svelte';
import { createArticle, openPage, query, signInTestAccount } from '#lib/testing/page-harness.ts';
import { SIMPLE_HOST } from './simple-host.ts';

export const DESKTOP_WIDTH = 1280;
export const PHONE_WIDTH = 320;

export class EditorHarness {
	readonly server = new FakeDraftServer();
	readonly local = new FakeLocalDrafts();
	readonly media = new FakeMediaServer();
	readonly reopen = vi.fn();

	async open(target: StudioTarget, width = DESKTOP_WIDTH) {
		signInTestAccount();
		const services = {
			api: this.server,
			profileDocuments: this.server.profileDocuments,
			local: this.local,
			lease: new FakeLeases().open(),
			writer: 'writer',
			createDocument: SIMPLE_HOST.createDocument
		};
		const result = await openDocument(target, services, false);
		if (result.kind !== 'ready') throw new Error(`Opening ended with ${result.kind}`);
		await openPage(width, Studio, {
			host: SIMPLE_HOST,
			opening: result.opening,
			services,
			mediaApi: this.media,
			onBound: () => undefined,
			onSignedIn: () => undefined,
			reopen: this.reopen,
			reloadAfterRedaction: () => undefined
		});
	}

	async openArticle(document: ArticleDocument, width = DESKTOP_WIDTH): Promise<PublishedArticle> {
		const article = createArticle(document);
		this.server.headRevisionId = article.revision.id;
		await this.open({ kind: 'article', article }, width);
		return article;
	}

	async readSaved(): Promise<ArticleDocument> {
		await vi.waitFor(() => expect(readSaveState()).toBe('saved'), { timeout: 10_000 });
		return this.server.only().document;
	}
}

export function readSaveState(): string | undefined {
	return query('[data-save-status]').dataset.saveStatus;
}

export function findRow(key: string): HTMLElement {
	return query(`[data-row-key="${key}"]`);
}

export function findField(key: string): HTMLElement {
	return query(`[data-edit-field="${key}"]`);
}

export function listRowKeys(): string[] {
	return Array.from(document.querySelectorAll<HTMLElement>('[data-row-key]')).map(
		(row) => row.dataset.rowKey ?? ''
	);
}
