// SPDX-License-Identifier: AGPL-3.0-only

import type { ApiFailure } from '#lib/api/client.ts';
import type { PublishedArticle } from '#lib/features/articles/api.ts';
import type { changeArticleLanguage } from '#lib/features/articles/change-language.ts';
import type { Account } from '#lib/features/auth/api.ts';
import { UNDETERMINED_LANGUAGE } from '#lib/features/documents/content-languages.ts';
import type { DraftApi } from '#lib/features/drafts/api.ts';
import {
	ACCOUNT_CHANGED,
	hasCode,
	hasUncertainOutcome,
	readDetail,
	SIGNED_OUT
} from '../drafts/failures.ts';

type ArticleAddress = Pick<PublishedArticle, 'language' | 'slug'>;

export interface PublishedLanguageOptions {
	article: ArticleAddress & Pick<PublishedArticle, 'id' | 'title'>;
	loadCredentials: DraftApi['loadCredentials'];
	readAccount: () => Account | null;
	changeLanguage: typeof changeArticleLanguage;
	refreshArticle: (articleId: string) => Promise<ArticleAddress | undefined>;
}

export interface LanguageChangeRequest {
	language: string;
	slug: string;
	reason: string;
}

export type LanguageChangeOutcome =
	| { kind: 'changed' }
	| { kind: 'language-conflict' }
	| { kind: 'slug-conflict' }
	| { kind: 'slug-taken' }
	| { kind: 'unconfirmed' }
	| { kind: 'failed'; failure: ApiFailure };

export class PublishedLanguage {
	readonly articleTitle: string;
	readonly #options: PublishedLanguageOptions;
	#current = $state('');
	#slug = $state('');
	#changes = 0;

	constructor(options: PublishedLanguageOptions) {
		this.#options = options;
		this.articleTitle = options.article.title;
		this.#adopt(options.article);
	}

	get current(): string {
		return this.#current;
	}

	get slug(): string {
		return this.#slug;
	}

	async change({ language, slug, reason }: LanguageChangeRequest): Promise<LanguageChangeOutcome> {
		const { article, changeLanguage, loadCredentials, readAccount } = this.#options;
		const lookup = await loadCredentials();
		if (lookup.kind === 'failed') return { kind: 'failed', failure: lookup.failure };
		if (lookup.kind === 'signed-out') return { kind: 'failed', failure: SIGNED_OUT };
		const { account, csrfToken } = lookup.credentials;
		const expectedAccount = readAccount();
		if (expectedAccount && expectedAccount.id !== account.id) {
			return { kind: 'failed', failure: ACCOUNT_CHANGED };
		}
		const result = await changeLanguage(csrfToken, article.id, {
			language,
			expectedLanguage: this.#current,
			...(slug !== this.#slug && { address: { slug, expectedSlug: this.#slug, reason } })
		});
		if (!result.ok) return this.#interpretFailure(result.failure);
		this.#adopt({ language, slug });
		void this.#refresh();
		return { kind: 'changed' };
	}

	#adopt({ language, slug }: ArticleAddress) {
		this.#current = language || UNDETERMINED_LANGUAGE;
		this.#slug = slug;
	}

	async #refresh() {
		const change = ++this.#changes;
		const { article, refreshArticle } = this.#options;
		const address = await refreshArticle(article.id);
		if (address && change === this.#changes) this.#adopt(address);
	}

	#interpretFailure(failure: ApiFailure): LanguageChangeOutcome {
		const language = readDetail(failure, 'current_language');
		if (hasCode(failure, 'language_conflict') && language !== undefined) {
			this.#current = language;
			return { kind: 'language-conflict' };
		}
		const slug = readDetail(failure, 'current_slug');
		if (hasCode(failure, 'slug_conflict') && slug !== undefined) {
			this.#slug = slug;
			return { kind: 'slug-conflict' };
		}
		if (hasCode(failure, 'slug_taken')) return { kind: 'slug-taken' };
		return hasUncertainOutcome(failure) ? { kind: 'unconfirmed' } : { kind: 'failed', failure };
	}
}
