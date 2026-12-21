// SPDX-License-Identifier: AGPL-3.0-only

import type { ApiFailure } from '#lib/api/client.ts';
import type { PublishedArticle } from '#lib/features/articles/api.ts';
import { displayArticleTitle } from '#lib/features/articles/title.ts';
import type { changeArticleTextKind } from '#lib/features/articles/change-text-kind.ts';
import {
	DEFAULT_TEXT_KIND,
	readTextKind,
	type TextKind
} from '#lib/features/articles/text-kind.ts';
import { hasCode, hasUncertainOutcome, readDetail } from '../drafts/failures.ts';
import { sendAsOpenedAccount, type AccountRequestOptions } from './account-request.ts';

export interface PublishedTextKindOptions extends AccountRequestOptions {
	article: Pick<PublishedArticle, 'id' | 'title' | 'textKind'>;
	changeTextKind: typeof changeArticleTextKind;
}

export type TextKindChangeOutcome =
	| { kind: 'changed' }
	| { kind: 'conflict' }
	| { kind: 'unconfirmed' }
	| { kind: 'failed'; failure: ApiFailure };

export class PublishedTextKind {
	readonly articleTitle: string;
	readonly #options: PublishedTextKindOptions;
	#textKind = $state<TextKind>(DEFAULT_TEXT_KIND);

	constructor(options: PublishedTextKindOptions) {
		this.#options = options;
		this.articleTitle = displayArticleTitle(options.article.title);
		this.#textKind = options.article.textKind ?? DEFAULT_TEXT_KIND;
	}

	get textKind(): TextKind {
		return this.#textKind;
	}

	async change(textKind: TextKind): Promise<TextKindChangeOutcome> {
		const { article, changeTextKind } = this.#options;
		const request = await sendAsOpenedAccount(this.#options, (csrfToken) =>
			changeTextKind(csrfToken, article.id, { textKind, expectedKind: this.#textKind })
		);
		if (!request.ok) return { kind: 'failed', failure: request.failure };
		if (request.value.ok) {
			this.#textKind = request.value.textKind;
			return { kind: 'changed' };
		}
		return this.#interpretFailure(request.value.failure);
	}

	#interpretFailure(failure: ApiFailure): TextKindChangeOutcome {
		const current = readTextKind(readDetail(failure, 'current'));
		if (hasCode(failure, 'text_kind_conflict') && current !== undefined) {
			this.#textKind = current;
			return { kind: 'conflict' };
		}
		return hasUncertainOutcome(failure) ? { kind: 'unconfirmed' } : { kind: 'failed', failure };
	}
}
