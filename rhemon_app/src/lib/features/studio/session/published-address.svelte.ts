// SPDX-License-Identifier: AGPL-3.0-only

import type { ApiFailure } from '#lib/api/client.ts';
import { createArticleReference } from '#lib/features/articles/address.ts';
import type { PublishedArticle } from '#lib/features/articles/api.ts';
import { displayArticleTitle } from '#lib/features/articles/title.ts';
import type {
	ArticleAddressResult,
	changeArticleLanguage,
	changeArticleSlug
} from '#lib/features/articles/change-address.ts';
import { UNDETERMINED_LANGUAGE } from '#lib/features/documents/content-languages.ts';
import { hasCode, hasUncertainOutcome, readDetail } from '../drafts/failures.ts';
import { sendAsOpenedAccount, type AccountRequestOptions } from './account-request.ts';

type LanguageAddress = Pick<PublishedArticle, 'language' | 'slug'>;

export interface PublishedAddressOptions extends AccountRequestOptions {
	article: LanguageAddress & Pick<PublishedArticle, 'id' | 'title'>;
	changeLanguage: typeof changeArticleLanguage;
	changeSlug: typeof changeArticleSlug;
	refreshArticle: (reference: string) => Promise<LanguageAddress | undefined>;
}

export interface SlugChangeRequest {
	slug: string;
	reason: string;
}

export interface LanguageChangeRequest extends SlugChangeRequest {
	language: string;
}

export type AddressChangeOutcome =
	| { kind: 'changed' }
	| { kind: 'language-conflict' }
	| { kind: 'slug-conflict' }
	| { kind: 'slug-taken' }
	| { kind: 'translation-exists'; articleId: string }
	| { kind: 'unconfirmed' }
	| { kind: 'failed'; failure: ApiFailure };

export class PublishedAddress {
	readonly articleTitle: string;
	readonly #options: PublishedAddressOptions;
	#language = $state('');
	#slug = $state('');
	#changes = 0;

	constructor(options: PublishedAddressOptions) {
		this.#options = options;
		this.articleTitle = displayArticleTitle(options.article.title);
		this.#adopt(options.article);
	}

	get language(): string {
		return this.#language;
	}

	get slug(): string {
		return this.#slug;
	}

	get hasLanguage(): boolean {
		return this.#language !== UNDETERMINED_LANGUAGE;
	}

	changeLanguage({ language, slug, reason }: LanguageChangeRequest): Promise<AddressChangeOutcome> {
		return this.#change({ language, slug }, (csrfToken) =>
			this.#options.changeLanguage(csrfToken, this.#options.article.id, {
				language,
				expectedLanguage: this.#language,
				...(slug !== this.#slug && { address: { slug, expectedSlug: this.#slug, reason } })
			})
		);
	}

	changeSlug({ slug, reason }: SlugChangeRequest): Promise<AddressChangeOutcome> {
		return this.#change({ language: this.#language, slug }, (csrfToken) =>
			this.#options.changeSlug(csrfToken, this.#options.article.id, {
				slug,
				expectedSlug: this.#slug,
				expectedLanguage: this.#language,
				reason
			})
		);
	}

	async #change(
		requested: LanguageAddress,
		send: (csrfToken: string) => Promise<ArticleAddressResult>
	): Promise<AddressChangeOutcome> {
		const request = await sendAsOpenedAccount(this.#options, send);
		if (!request.ok) return { kind: 'failed', failure: request.failure };
		const result = request.value;
		if (!result.ok) return this.#interpretFailure(result.failure);
		const previous = { language: this.#language, slug: this.#slug };
		this.#adopt(requested);
		void this.#refresh([previous, requested]);
		return { kind: 'changed' };
	}

	#adopt({ language, slug }: LanguageAddress) {
		this.#language = language || UNDETERMINED_LANGUAGE;
		this.#slug = slug;
	}

	async #refresh(addresses: readonly LanguageAddress[]) {
		const change = ++this.#changes;
		const { article, refreshArticle } = this.#options;
		for (const address of addresses) void refreshArticle(createArticleReference(address));
		const current = await refreshArticle(article.id);
		if (current && change === this.#changes) this.#adopt(current);
	}

	#interpretFailure(failure: ApiFailure): AddressChangeOutcome {
		const language = readDetail(failure, 'current_language');
		if (hasCode(failure, 'language_conflict') && language !== undefined) {
			this.#language = language;
			return { kind: 'language-conflict' };
		}
		const slug = readDetail(failure, 'current_slug');
		if (hasCode(failure, 'slug_conflict') && slug !== undefined) {
			this.#slug = slug;
			return { kind: 'slug-conflict' };
		}
		if (hasCode(failure, 'slug_taken')) return { kind: 'slug-taken' };
		const articleId = readDetail(failure, 'article_id');
		if (hasCode(failure, 'translation_exists') && articleId !== undefined) {
			return { kind: 'translation-exists', articleId };
		}
		return hasUncertainOutcome(failure) ? { kind: 'unconfirmed' } : { kind: 'failed', failure };
	}
}
