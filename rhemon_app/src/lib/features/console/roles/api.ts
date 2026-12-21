// SPDX-License-Identifier: AGPL-3.0-only

import {
	getApiJson,
	interpretResult,
	isRecord,
	readAll,
	type ApiOutcome,
	type ApiPath,
	type ApiResult
} from '#lib/api/client.ts';
import { readRoleReference, type RoleReference } from '../permissions.ts';
import { sendConsoleChange } from '../send-change.ts';

export interface Role extends RoleReference {
	permissions: readonly string[];
}

export interface CatalogPermission {
	key: string;
	description: string;
}

export const MAX_ROLE_NAME_LENGTH = 64;

function readKey(value: unknown): string | null {
	return typeof value === 'string' ? value : null;
}

export function readRole(value: unknown): Role | null {
	const reference = readRoleReference(value);
	const permissions = isRecord(value) ? readAll(value.permissions, readKey) : null;
	return reference && permissions ? { ...reference, permissions } : null;
}

function readCatalogPermission(value: unknown): CatalogPermission | null {
	if (!isRecord(value)) return null;
	const { key, description } = value;
	return typeof key === 'string' && typeof description === 'string' ? { key, description } : null;
}

export function readPermissionCatalog(body: unknown): CatalogPermission[] | null {
	return isRecord(body) ? readAll(body.permissions, readCatalogPermission) : null;
}

function readRoleResponse(body: unknown): Role | null {
	return isRecord(body) ? readRole(body.role) : null;
}

function rolePath(roleId: string): ApiPath {
	return `/api/v1/roles/${encodeURIComponent(roleId)}`;
}

function rolePermissionPath(roleId: string, permission: string): ApiPath {
	return `/api/v1/roles/${encodeURIComponent(roleId)}/permissions/${encodeURIComponent(permission)}`;
}

function identityRolesPath(identityId: string): ApiPath {
	return `/api/v1/identities/${encodeURIComponent(identityId)}/roles`;
}

function identityRolePath(identityId: string, roleId: string): ApiPath {
	return `/api/v1/identities/${encodeURIComponent(identityId)}/roles/${encodeURIComponent(roleId)}`;
}

export async function loadPermissionCatalog(): Promise<ApiOutcome<CatalogPermission[]>> {
	return interpretResult(await getApiJson('/api/v1/permissions'), readPermissionCatalog);
}

export async function loadRoles(): Promise<ApiOutcome<Role[]>> {
	return interpretResult(await getApiJson('/api/v1/roles'), (body) =>
		isRecord(body) ? readAll(body.roles, readRole) : null
	);
}

export async function loadRole(roleId: string): Promise<ApiOutcome<Role>> {
	return interpretResult(await getApiJson(rolePath(roleId)), readRoleResponse);
}

export async function createRole(
	name: string,
	permissions: readonly string[]
): Promise<ApiOutcome<Role>> {
	return interpretResult(
		await sendConsoleChange('POST', '/api/v1/roles', { name, permissions }),
		readRoleResponse
	);
}

export async function renameRole(roleId: string, name: string): Promise<ApiOutcome<Role>> {
	return interpretResult(
		await sendConsoleChange('PATCH', rolePath(roleId), { name }),
		readRoleResponse
	);
}

export function deleteRole(roleId: string): Promise<ApiResult> {
	return sendConsoleChange('DELETE', rolePath(roleId));
}

export function grantRolePermission(roleId: string, permission: string): Promise<ApiResult> {
	return sendConsoleChange('PUT', rolePermissionPath(roleId, permission));
}

export function revokeRolePermission(roleId: string, permission: string): Promise<ApiResult> {
	return sendConsoleChange('DELETE', rolePermissionPath(roleId, permission));
}

export async function loadIdentityRoles(identityId: string): Promise<ApiOutcome<RoleReference[]>> {
	return interpretResult(await getApiJson(identityRolesPath(identityId)), (body) =>
		isRecord(body) ? readAll(body.roles, readRoleReference) : null
	);
}

export function assignRole(identityId: string, roleId: string): Promise<ApiResult> {
	return sendConsoleChange('PUT', identityRolePath(identityId, roleId));
}

export function unassignRole(identityId: string, roleId: string): Promise<ApiResult> {
	return sendConsoleChange('DELETE', identityRolePath(identityId, roleId));
}
