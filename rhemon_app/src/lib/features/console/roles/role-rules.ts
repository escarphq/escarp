// SPDX-License-Identifier: AGPL-3.0-only

import type { Role } from './api.ts';

export interface OfferedRoles {
	assignable: Role[];
	exceeding: Role[];
}

export function listMissingPermissions(
	required: readonly string[],
	own: ReadonlySet<string>
): string[] {
	return required.filter((permission) => !own.has(permission));
}

export function listOfferedRoles(
	roles: readonly Role[],
	heldRoleIds: ReadonlySet<string>,
	own: ReadonlySet<string>
): OfferedRoles {
	const available = roles.filter((role) => !heldRoleIds.has(role.id));
	const exceeds = (role: Role) => listMissingPermissions(role.permissions, own).length > 0;
	return {
		assignable: available.filter((role) => !exceeds(role)),
		exceeding: available.filter(exceeds)
	};
}
