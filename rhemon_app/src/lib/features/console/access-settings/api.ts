// SPDX-License-Identifier: AGPL-3.0-only

import { getApiJson, interpretResult, isRecord, type ApiOutcome } from '#lib/api/client.ts';
import {
	readInstanceSettings,
	type InstanceAccess,
	type RegistrationMode
} from '#lib/features/instance-access/instance.ts';
import { readActor, type IdentityReference } from '../identities/api.ts';
import { sendConsoleChange } from '../send-change.ts';

export const ACCESS_MODES: readonly InstanceAccess[] = ['public', 'private'];
export const REGISTRATION_MODES: readonly RegistrationMode[] = [
	'open',
	'invitation_only',
	'closed'
];

export interface AccessSettings {
	access: InstanceAccess;
	registration: RegistrationMode;
	updatedAt: string;
	updatedBy: IdentityReference | null;
}

export type AccessSettingsChange = Partial<Pick<AccessSettings, 'access' | 'registration'>>;

function readAccessSettings(body: unknown): AccessSettings | null {
	if (!isRecord(body) || !isRecord(body.settings)) return null;
	const modes = readInstanceSettings(body.settings);
	const updatedAt = body.settings.updated_at;
	const updatedBy = readActor(body.settings.updated_by);
	if (modes === null || typeof updatedAt !== 'string' || updatedBy === undefined) return null;
	return { ...modes, updatedAt, updatedBy };
}

export async function loadAccessSettings(): Promise<ApiOutcome<AccessSettings>> {
	return interpretResult(await getApiJson('/api/v1/instance/settings'), readAccessSettings);
}

export async function changeAccessSettings(
	change: AccessSettingsChange
): Promise<ApiOutcome<AccessSettings>> {
	return interpretResult(
		await sendConsoleChange('PATCH', '/api/v1/instance/settings', change),
		readAccessSettings
	);
}
