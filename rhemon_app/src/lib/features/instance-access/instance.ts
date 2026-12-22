// SPDX-License-Identifier: AGPL-3.0-only

import { isRecord } from '#lib/api/client.ts';

export type InstanceAccess = 'public' | 'private';

export type RegistrationMode = 'open' | 'invitation_only' | 'closed';

export interface InstanceSettings {
	access: InstanceAccess;
	registration: RegistrationMode;
}

export type Admission = 'admitted' | 'waiting' | 'signed-out' | 'unavailable';

export interface AccessState {
	instance: InstanceSettings | null;
	admission: Admission | null;
}

const ACCESS_VALUES: readonly string[] = ['public', 'private'];
const REGISTRATION_VALUES: readonly string[] = ['open', 'invitation_only', 'closed'];

export function readInstanceSettings(body: unknown): InstanceSettings | null {
	if (!isRecord(body)) return null;
	const { access, registration } = body;
	if (typeof access !== 'string' || !ACCESS_VALUES.includes(access)) return null;
	if (typeof registration !== 'string' || !REGISTRATION_VALUES.includes(registration)) return null;
	return { access: access as InstanceAccess, registration: registration as RegistrationMode };
}

export function isPrivate(settings: InstanceSettings | null | undefined): boolean {
	return settings?.access === 'private';
}

export function readAdmitted(body: unknown): boolean | null {
	return isRecord(body) && typeof body.admitted === 'boolean' ? body.admitted : null;
}
