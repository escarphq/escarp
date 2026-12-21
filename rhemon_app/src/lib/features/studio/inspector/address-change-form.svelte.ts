// SPDX-License-Identifier: AGPL-3.0-only

import { m } from '#lib/paraglide/messages.js';
import { hasCode } from '../drafts/failures.ts';
import { describeFailure } from '../drafts/messages.ts';
import { findSlugProblem } from '../drafts/slug.ts';
import { describeArticleUrl } from '#lib/features/articles/article-reference.ts';
import type {
	AddressChangeOutcome,
	LanguageChangeRequest,
	PublishedAddress
} from '../session/published-address.svelte.ts';

export interface AddressChangeFormOptions {
	address: PublishedAddress;
	choosesSlug: boolean;
	readLanguage: () => string;
	send: (request: LanguageChangeRequest) => Promise<AddressChangeOutcome>;
}

export class AddressChangeForm {
	slugInput = $state('');
	reason = $state('');
	slugError = $state<string | undefined>();
	reasonError = $state<string | undefined>();
	choosesSlug = $state(false);
	busy = $state(false);
	outcome = $state.raw<AddressChangeOutcome | undefined>();
	#taken = $state.raw<{ language: string; slug: string } | undefined>();
	readonly #options: AddressChangeFormOptions;

	constructor(options: AddressChangeFormOptions) {
		this.#options = options;
		this.slugInput = options.address.slug;
		this.choosesSlug = options.choosesSlug;
	}

	get language(): string {
		return this.#options.readLanguage();
	}

	get slug(): string {
		return this.choosesSlug ? this.slugInput.trim() : this.#options.address.slug;
	}

	get changesSlug(): boolean {
		return this.slug !== this.#options.address.slug;
	}

	get isTaken(): boolean {
		return this.#taken?.language === this.language && this.#taken.slug === this.slug;
	}

	get preview(): string | undefined {
		return findSlugProblem(this.slug) === undefined
			? describeArticleUrl(this.language, this.slug)
			: undefined;
	}

	async submit(): Promise<boolean> {
		if (this.busy || this.isTaken || this.#findInputProblem()) return false;
		const requested = { language: this.language, slug: this.slug };
		this.busy = true;
		const outcome = await this.#options.send({ ...requested, reason: this.reason.trim() });
		this.outcome = outcome;
		this.busy = false;
		if (outcome.kind === 'slug-taken') {
			this.#taken = requested;
			this.choosesSlug = true;
		}
		if (outcome.kind === 'failed' && hasCode(outcome.failure, 'invalid_slug')) {
			this.slugError = describeFailure(outcome.failure);
		}
		if (outcome.kind === 'failed' && hasCode(outcome.failure, 'invalid_reason')) {
			this.reasonError = describeFailure(outcome.failure);
		}
		return outcome.kind === 'changed';
	}

	#findInputProblem(): boolean {
		this.slugError = this.changesSlug ? findSlugProblem(this.slug) : undefined;
		this.reasonError =
			this.changesSlug && this.reason.trim() === ''
				? m.studio_address_reason_required()
				: undefined;
		return this.slugError !== undefined || this.reasonError !== undefined;
	}
}
