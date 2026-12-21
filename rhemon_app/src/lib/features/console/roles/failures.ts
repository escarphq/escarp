// SPDX-License-Identifier: AGPL-3.0-only

import type { ApiFailure } from '#lib/api/client.ts';
import { describeSettingsFailure } from '#lib/features/account-settings/failures.ts';
import { m } from '#lib/paraglide/messages.js';

type RoleChange = 'create' | 'role' | 'account';

export interface RoleFailure {
	field?: 'name';
	message: string;
	stale: boolean;
}

const NOT_FOUND_STATUS = 404;

const DENIED_MESSAGES: Record<RoleChange, () => string> = {
	create: m.console_roles_denied_create,
	role: m.console_roles_denied_role,
	account: m.console_roles_denied_account
};

export function describeRoleFailure(failure: ApiFailure, change: RoleChange): RoleFailure {
	if (failure.kind === 'error') {
		switch (failure.code) {
			case 'invalid_role_name':
				return { field: 'name', message: m.console_roles_name_invalid(), stale: false };
			case 'role_name_taken':
				return { field: 'name', message: m.console_roles_name_taken(), stale: false };
			case 'role_limit_reached':
				return { message: m.console_roles_limit_reached(), stale: false };
			case 'last_administrator':
				return { message: m.console_roles_last_administrator(), stale: false };
			case 'identity_not_eligible':
				return { message: m.console_roles_not_eligible(), stale: true };
			case 'permission_denied':
				return { message: DENIED_MESSAGES[change](), stale: true };
		}
		if (failure.status === NOT_FOUND_STATUS) {
			return { message: m.console_roles_outdated(), stale: true };
		}
	}
	return { message: describeSettingsFailure(failure), stale: false };
}
