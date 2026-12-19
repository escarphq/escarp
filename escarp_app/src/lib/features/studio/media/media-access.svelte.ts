// SPDX-License-Identifier: AGPL-3.0-only

import type { ApiFailure, ApiOutcome } from '#lib/api/client.ts';
import type { Account } from '#lib/features/auth/api.ts';
import type { Credentials, CredentialsLookup } from '#lib/features/drafts/api.ts';
import { hasCode, hasStatus } from '../drafts/failures.ts';

export type AccessState = 'open' | 'signed-out' | 'other-account';

export interface MediaAccessOptions {
	loadCredentials: () => Promise<CredentialsLookup>;
	readOwner: () => Account | null;
}

export const SIGNED_OUT: ApiFailure = {
	kind: 'error',
	status: 401,
	code: 'unauthenticated',
	retryAfterSeconds: null
};

export const OTHER_ACCOUNT: ApiFailure = {
	kind: 'error',
	status: 409,
	code: 'other_account',
	retryAfterSeconds: null
};

export class MediaAccess {
	readonly #options: MediaAccessOptions;
	#credentials: Credentials | null = null;
	#account: Account | null = null;
	#state = $state<AccessState>('open');

	constructor(options: MediaAccessOptions) {
		this.#options = options;
	}

	get state(): AccessState {
		return this.#state;
	}

	get owner(): Account | null {
		return this.#options.readOwner() ?? this.#account;
	}

	async identify(): Promise<ApiOutcome<Credentials>> {
		const lookup = await this.#options.loadCredentials();
		if (lookup.kind === 'failed') return { ok: false, failure: lookup.failure };
		if (lookup.kind === 'signed-out') return this.#close('signed-out', SIGNED_OUT);
		const { credentials } = lookup;
		const { owner } = this;
		if (owner !== null && owner.id !== credentials.account.id) {
			return this.#close('other-account', OTHER_ACCOUNT);
		}
		this.#account = credentials.account;
		this.#credentials = credentials;
		this.#state = 'open';
		return { ok: true, value: credentials };
	}

	async write<T>(request: (csrfToken: string) => Promise<ApiOutcome<T>>): Promise<ApiOutcome<T>> {
		const credentials = this.#usableCredentials();
		const identified = credentials
			? ({ ok: true, value: credentials } as const)
			: await this.identify();
		if (!identified.ok) return identified;
		const outcome = await request(identified.value.csrfToken);
		if (outcome.ok || !hasCode(outcome.failure, 'csrf_token_invalid')) {
			return this.#noticeSignOut(outcome);
		}
		const renewed = await this.identify();
		return renewed.ok ? this.#noticeSignOut(await request(renewed.value.csrfToken)) : renewed;
	}

	async read<T>(
		request: () => Promise<ApiOutcome<T>>,
		needsConfirmation: (value: T) => boolean = () => true
	): Promise<ApiOutcome<T>> {
		const outcome = this.#noticeSignOut(await request());
		if (!outcome.ok || !needsConfirmation(outcome.value)) return outcome;
		const identified = await this.identify();
		return identified.ok ? outcome : identified;
	}

	#usableCredentials(): Credentials | null {
		const credentials = this.#credentials;
		return credentials && credentials.account.id === this.owner?.id ? credentials : null;
	}

	#noticeSignOut<T>(outcome: ApiOutcome<T>): ApiOutcome<T> {
		if (!outcome.ok && hasStatus(outcome.failure, 401)) this.#close('signed-out', SIGNED_OUT);
		return outcome;
	}

	#close(state: AccessState, failure: ApiFailure): { ok: false; failure: ApiFailure } {
		this.#credentials = null;
		this.#state = state;
		return { ok: false, failure };
	}
}
