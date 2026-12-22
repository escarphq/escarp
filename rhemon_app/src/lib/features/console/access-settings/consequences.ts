// SPDX-License-Identifier: AGPL-3.0-only

import type { InstanceAccess, RegistrationMode } from '#lib/features/instance-access/instance.ts';
import { m } from '#lib/paraglide/messages.js';
import type { AccessSettings, AccessSettingsChange } from './api.ts';

const ACCESS_CONSEQUENCES: Record<InstanceAccess, readonly (() => string)[]> = {
	private: [
		m.console_access_consequence_private_readers,
		m.console_access_consequence_private_sessions,
		m.console_access_consequence_private_caches,
		m.console_access_consequence_private_own_admission
	],
	public: [
		m.console_access_consequence_public_readers,
		m.console_access_consequence_public_admissions
	]
};

const REGISTRATION_CONSEQUENCES: Record<RegistrationMode, readonly (() => string)[]> = {
	open: [m.console_access_consequence_open],
	invitation_only: [m.console_access_consequence_invitation_only],
	closed: [m.console_access_consequence_closed]
};

export function findChange(
	current: AccessSettings,
	access: InstanceAccess,
	registration: RegistrationMode
): AccessSettingsChange {
	return {
		...(access !== current.access && { access }),
		...(registration !== current.registration && { registration })
	};
}

export function listConsequences(change: AccessSettingsChange, registration: RegistrationMode) {
	const access = change.access ? ACCESS_CONSEQUENCES[change.access] : [];
	const registrationChange = change.registration ? REGISTRATION_CONSEQUENCES[registration] : [];
	const privateOpen =
		change.access === 'private' && registration === 'open'
			? [m.console_access_consequence_private_open]
			: [];
	return [...access, ...registrationChange, ...privateOpen].map((describe) => describe());
}
