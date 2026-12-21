// SPDX-License-Identifier: AGPL-3.0-only

import {
	getApiJson,
	interpretResult,
	isRecord,
	readAll,
	type ApiOutcome
} from '#lib/api/client.ts';

export interface RoleReference {
	id: string;
	name: string;
}

export interface OwnPermissions {
	roles: readonly RoleReference[];
	permissions: ReadonlySet<string>;
}

export const NO_PERMISSIONS: ReadonlySet<string> = new Set();

export function readRoleReference(value: unknown): RoleReference | null {
	if (!isRecord(value)) return null;
	const { id, name } = value;
	return typeof id === 'string' && typeof name === 'string' ? { id, name } : null;
}

function readPermissionKey(value: unknown): string | null {
	return typeof value === 'string' ? value : null;
}

export function readOwnPermissions(body: unknown): OwnPermissions | null {
	if (!isRecord(body)) return null;
	const roles = readAll(body.roles, readRoleReference);
	const permissions = readAll(body.permissions, readPermissionKey);
	return roles && permissions ? { roles, permissions: new Set(permissions) } : null;
}

export async function loadOwnPermissions(): Promise<ApiOutcome<OwnPermissions>> {
	return interpretResult(await getApiJson('/api/v1/account/permissions'), readOwnPermissions);
}
