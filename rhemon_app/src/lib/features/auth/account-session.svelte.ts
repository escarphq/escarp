// SPDX-License-Identifier: AGPL-3.0-only

import { createContext } from 'svelte';
import { loadAccount, signOut, type Account, type SignOutResult } from './api.ts';

type SessionStatus = 'unknown' | 'signed-out' | 'signed-in';

export class AccountSession {
	status = $state<SessionStatus>('unknown');
	account = $state<Account | null>(null);
	signingOut = $state(false);

	async refresh(): Promise<void> {
		const lookup = await loadAccount();
		if (lookup.kind === 'signed-in') {
			this.signedIn(lookup.account);
		} else if (lookup.kind === 'signed-out') {
			this.signedOut();
		} else {
			this.status = 'signed-out';
			console.error('The account could not be loaded.', lookup.failure);
		}
	}

	signedIn(account: Account): void {
		this.account = account;
		this.status = 'signed-in';
	}

	async signOut(): Promise<SignOutResult> {
		this.signingOut = true;
		const result = await signOut();
		this.signingOut = false;
		if (result.ok) this.signedOut();
		return result;
	}

	private signedOut(): void {
		this.account = null;
		this.status = 'signed-out';
	}
}

export const [getAccountSession, setAccountSession] = createContext<AccountSession>();
