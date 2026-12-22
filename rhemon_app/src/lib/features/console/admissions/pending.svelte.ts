// SPDX-License-Identifier: AGPL-3.0-only

import type { ApiFailure } from '#lib/api/client.ts';
import { isStaleState } from '../action-outcome.ts';
import { CursorList } from '../cursor-list.svelte.ts';
import {
	grantAdmission,
	loadAdmissionSummary,
	loadPendingAccounts,
	type AdmissionSummary,
	type PendingAccount
} from './api.ts';
import { describeAdmissionFailure } from './failures.ts';

export type PendingAdmissionResult = { ok: true } | { ok: false; message: string };

export class PendingAdmissions {
	username = $state('');
	summary = $state.raw<AdmissionSummary | null>(null);
	summaryFailure = $state.raw<ApiFailure | null>(null);
	admitting = $state<string | null>(null);
	readonly list = new CursorList<PendingAccount>((cursor) =>
		loadPendingAccounts(this.username, cursor)
	);

	get filtered(): boolean {
		return this.username !== '';
	}

	async reload(): Promise<void> {
		await Promise.all([this.list.reload(), this.reloadSummary()]);
	}

	async reloadSummary(): Promise<void> {
		this.summaryFailure = null;
		const result = await loadAdmissionSummary();
		if (result.ok) this.summary = result.value;
		else this.summaryFailure = result.failure;
	}

	showUsername(username: string): void {
		this.username = username;
		this.list.clear();
		void this.list.reload();
	}

	async admit(account: PendingAccount): Promise<PendingAdmissionResult | null> {
		if (this.admitting !== null) return null;
		this.admitting = account.id;
		const result = await grantAdmission(account.id);
		this.admitting = null;
		if (result.ok) {
			await this.reload();
			return { ok: true };
		}
		if (isStaleState(result.failure)) await this.reload();
		return { ok: false, message: describeAdmissionFailure(result.failure) };
	}
}
