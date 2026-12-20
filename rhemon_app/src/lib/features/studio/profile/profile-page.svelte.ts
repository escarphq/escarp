// SPDX-License-Identifier: AGPL-3.0-only

import type { ApiFailure } from '#lib/api/client.ts';
import type { Account } from '#lib/features/auth/api.ts';
import type { DraftApi } from '#lib/features/drafts/api.ts';
import { loadPublicProfile, type PublicProfile } from '#lib/features/profiles/api.ts';
import type {
	OwnProfileDocument,
	OwnProfileDocumentApi,
	ProfileDocumentChange,
	ProfileDocumentVisibility
} from '#lib/features/profiles/own-document.ts';
import { ACCOUNT_CHANGED, hasCode, hasStatus } from '../drafts/failures.ts';

export interface ProfilePageOptions {
	account: Account;
	published: OwnProfileDocument | null;
	api: OwnProfileDocumentApi;
	loadCredentials: DraftApi['loadCredentials'];
}

const SIGNED_OUT: ApiFailure = {
	kind: 'error',
	status: 401,
	code: 'unauthenticated',
	retryAfterSeconds: null
};

export class ProfilePage {
	readonly account: Account;
	readonly #options: ProfilePageOptions;
	#published = $state.raw<OwnProfileDocument | null>(null);
	#header = $state.raw<PublicProfile | undefined>();

	constructor(options: ProfilePageOptions) {
		this.#options = options;
		this.account = options.account;
		this.#published = options.published;
	}

	get published(): OwnProfileDocument | null {
		return this.#published;
	}

	get header(): PublicProfile | undefined {
		return this.#header;
	}

	async loadHeader(): Promise<void> {
		const outcome = await loadPublicProfile(fetch, this.account.username);
		if (outcome.ok) this.#header = outcome.value;
	}

	async setVisibility(visibility: ProfileDocumentVisibility): Promise<ProfileDocumentChange> {
		const change = await this.#change((csrfToken) =>
			this.#options.api.setVisibility(csrfToken, visibility)
		);
		if (change.ok && this.#published) this.#published = { ...this.#published, visibility };
		return change;
	}

	async delete(): Promise<ProfileDocumentChange> {
		const revisionId = this.#published?.revisionId;
		if (revisionId === undefined) return { ok: true };
		const change = await this.#change((csrfToken) =>
			this.#options.api.delete(csrfToken, revisionId)
		);
		if (change.ok) this.#published = null;
		return change;
	}

	async #change(
		request: (csrfToken: string) => Promise<ProfileDocumentChange>
	): Promise<ProfileDocumentChange> {
		const lookup = await this.#options.loadCredentials();
		if (lookup.kind === 'failed') return { ok: false, failure: lookup.failure };
		if (lookup.kind === 'signed-out') return { ok: false, failure: SIGNED_OUT };
		const { account, csrfToken } = lookup.credentials;
		if (account.id !== this.account.id) return { ok: false, failure: ACCOUNT_CHANGED };
		const change = await request(csrfToken);
		if (!change.ok && isOutdated(change.failure)) await this.#refresh();
		return change;
	}

	async #refresh(): Promise<void> {
		const current = await this.#options.api.load();
		if (current.ok) this.#published = current.value;
	}
}

function isOutdated(failure: ApiFailure): boolean {
	return hasStatus(failure, 404) || hasCode(failure, 'revision_conflict');
}
