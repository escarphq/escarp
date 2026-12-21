// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import type { ApiFailure } from '#lib/api/client.ts';
import { readPermissionCatalog, readRole } from './api.ts';
import { describeRoleFailure } from './failures.ts';
import { describePermission, listPermissionNames } from './permission-texts.ts';
import { listMissingPermissions, listOfferedRoles } from './role-rules.ts';

const reviewer = { id: '1', name: 'Reviewer', permissions: ['reports.manage'] };
const steward = { id: '2', name: 'Steward', permissions: ['roles.assign', 'roles.manage'] };

function refuse(status: number, code: string): ApiFailure {
	return { kind: 'error', status, code, retryAfterSeconds: null };
}

describe('reading roles', () => {
	it('reads roles and the catalog', () => {
		expect(readRole({ ...reviewer, created_at: 'x' })).toEqual(reviewer);
		expect(readPermissionCatalog({ permissions: [{ key: 'a.b', description: 'Text.' }] })).toEqual([
			{ key: 'a.b', description: 'Text.' }
		]);
	});

	it.each([null, { id: '1', name: 'Reviewer' }, { ...reviewer, permissions: [1] }])(
		'rejects %j',
		(value) => {
			expect(readRole(value)).toBeNull();
		}
	);
});

describe('permission texts', () => {
	it('falls back to the text of the server for unknown permissions', () => {
		expect(describePermission({ key: 'maps.edit', description: 'Edit maps.' })).toEqual({
			label: 'maps.edit',
			description: 'Edit maps.',
			translated: false
		});
		expect(listPermissionNames(['roles.manage', 'maps.edit'])).toBe('Manage roles and maps.edit');
	});
});

describe('role rules', () => {
	it('lists what the caller lacks', () => {
		expect(listMissingPermissions(steward.permissions, new Set(['roles.assign']))).toEqual([
			'roles.manage'
		]);
	});

	it('separates roles beyond the permissions of the caller', () => {
		const own = new Set(['roles.assign', 'reports.manage']);

		expect(listOfferedRoles([reviewer, steward], new Set(), own)).toEqual({
			assignable: [reviewer],
			exceeding: [steward]
		});
		expect(listOfferedRoles([reviewer, steward], new Set(['1', '2']), own)).toEqual({
			assignable: [],
			exceeding: []
		});
	});
});

describe('describeRoleFailure', () => {
	it.each([
		['role_name_taken', 409, 'name', 'already has this name'],
		['invalid_role_name', 400, 'name', '1 to 64'],
		['role_limit_reached', 409, undefined, 'maximum number'],
		['last_administrator', 409, undefined, 'at least one account'],
		['identity_not_eligible', 409, undefined, 'confirmed email address'],
		['not_found', 404, undefined, 'no longer exists'],
		['csrf_token_invalid', 403, undefined, 'could not be confirmed']
	])('explains %s', (code, status, field, text) => {
		const described = describeRoleFailure(refuse(status, code), 'role');

		expect(described.field).toBe(field);
		expect(described.message).toContain(text);
	});

	it('explains a refusal by what was changed', () => {
		const refusal = refuse(403, 'permission_denied');

		expect(describeRoleFailure(refusal, 'create').message).toContain('have yourself');
		expect(describeRoleFailure(refusal, 'role').message).toContain('an account with this role');
		expect(describeRoleFailure(refusal, 'account').message).toContain('this account');
		expect(describeRoleFailure(refusal, 'role').stale).toBe(true);
	});
});
