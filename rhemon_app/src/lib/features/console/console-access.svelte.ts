// SPDX-License-Identifier: AGPL-3.0-only

import { createContext, untrack } from 'svelte';
import type { ApiFailure } from '#lib/api/client.ts';
import { loadOwnPermissions, NO_PERMISSIONS, type RoleReference } from './permissions.ts';
import { CONSOLE_SECTIONS, isSectionAvailable, type ConsoleSection } from './sections.ts';

type AccessStatus = 'idle' | 'loading' | 'ready' | 'failed';

export class ConsoleAccess {
	status = $state<AccessStatus>('idle');
	roles = $state.raw<readonly RoleReference[]>([]);
	permissions = $state.raw<ReadonlySet<string>>(NO_PERMISSIONS);
	failure = $state.raw<ApiFailure | null>(null);
	#accountId: string | null = null;

	get sections(): readonly ConsoleSection[] {
		return CONSOLE_SECTIONS.filter((section) => isSectionAvailable(section, this.permissions));
	}

	can(permission: string): boolean {
		return this.permissions.has(permission);
	}

	async ensure(accountId: string): Promise<void> {
		const status = untrack(() => this.status);
		const current = this.#accountId === accountId;
		if (current && (status === 'loading' || status === 'ready')) return;
		await this.load(accountId);
	}

	async load(accountId: string): Promise<void> {
		if (this.#accountId !== accountId) this.clear();
		this.#accountId = accountId;
		this.status = 'loading';
		const result = await loadOwnPermissions();
		if (this.#accountId !== accountId) return;
		if (!result.ok) {
			this.failure = result.failure;
			this.status = 'failed';
			return;
		}
		this.roles = result.value.roles;
		this.permissions = result.value.permissions;
		this.failure = null;
		this.status = 'ready';
	}

	clear(): void {
		this.#accountId = null;
		this.status = 'idle';
		this.roles = [];
		this.permissions = NO_PERMISSIONS;
		this.failure = null;
	}
}

export const [getConsoleAccess, setConsoleAccess] = createContext<ConsoleAccess>();
