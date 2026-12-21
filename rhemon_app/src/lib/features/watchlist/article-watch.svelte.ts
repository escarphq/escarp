// SPDX-License-Identifier: AGPL-3.0-only

import type { ApiFailure } from '#lib/api/client.ts';
import type { AccountSession } from '#lib/features/auth/account-session.svelte.ts';
import { loadWatching, unwatchArticle, watchArticle } from './api.ts';

const HTTP_NOT_FOUND = 404;

export class ArticleWatch {
	watching = $state<boolean | null>(null);
	pending = $state(false);
	failure = $state.raw<ApiFailure | null>(null);
	#subject: { article: string; signal: AbortSignal } | null = null;

	constructor(session: AccountSession, getArticle: () => string | null) {
		const accountId = $derived(session.status === 'signed-in' ? session.account?.id : undefined);

		$effect(() => {
			const article = getArticle();
			if (accountId === undefined || article === null) return;
			const request = new AbortController();
			this.#subject = { article, signal: request.signal };
			void this.#load(article, request.signal);
			return () => {
				request.abort();
				this.#subject = null;
				this.watching = null;
				this.pending = false;
				this.failure = null;
			};
		});
	}

	async toggle(): Promise<void> {
		if (this.#subject === null || this.watching === null || this.pending) return;
		const { article, signal } = this.#subject;
		const watching = !this.watching;
		this.pending = true;
		this.failure = null;
		const result = await (watching ? watchArticle(article) : unwatchArticle(article));
		if (signal.aborted) return;
		this.pending = false;
		if (result.ok) this.watching = watching;
		else this.failure = result.failure;
	}

	async #load(article: string, signal: AbortSignal): Promise<void> {
		const result = await loadWatching(article, signal);
		if (signal.aborted) return;
		if (result.ok) {
			this.watching = result.value;
			return;
		}
		if (result.failure.kind === 'error' && result.failure.status === HTTP_NOT_FOUND) return;
		console.error('The watch state could not be loaded.', result.failure);
	}
}
