// SPDX-License-Identifier: AGPL-3.0-only

import type { ApiFailure } from '#lib/api/client.ts';
import type { Account } from '#lib/features/auth/api.ts';
import type { DraftApi } from '#lib/features/drafts/api.ts';
import { ACCOUNT_CHANGED, SIGNED_OUT } from '../drafts/failures.ts';

export interface AccountRequestOptions {
	loadCredentials: DraftApi['loadCredentials'];
	readAccount: () => Account;
}

export type AccountRequest<T> = { ok: true; value: T } | { ok: false; failure: ApiFailure };

export async function sendAsOpenedAccount<T>(
	{ loadCredentials, readAccount }: AccountRequestOptions,
	send: (csrfToken: string) => Promise<T>
): Promise<AccountRequest<T>> {
	const lookup = await loadCredentials();
	if (lookup.kind === 'failed') return { ok: false, failure: lookup.failure };
	if (lookup.kind === 'signed-out') return { ok: false, failure: SIGNED_OUT };
	const { account, csrfToken } = lookup.credentials;
	if (readAccount().id !== account.id) return { ok: false, failure: ACCOUNT_CHANGED };
	return { ok: true, value: await send(csrfToken) };
}
