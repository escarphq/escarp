// SPDX-License-Identifier: AGPL-3.0-only

import type { InstanceAccess, RegistrationMode } from '#lib/features/instance-access/instance.ts';
import { m } from '#lib/paraglide/messages.js';

interface ModeText {
	label: () => string;
	hint: () => string;
}

export const ACCESS_TEXTS: Record<InstanceAccess, ModeText> = {
	public: { label: m.console_access_public, hint: m.console_access_public_hint },
	private: { label: m.console_access_private, hint: m.console_access_private_hint }
};

export const REGISTRATION_TEXTS: Record<RegistrationMode, ModeText> = {
	open: {
		label: m.console_access_registration_open,
		hint: m.console_access_registration_open_hint
	},
	invitation_only: {
		label: m.console_access_registration_invitation_only,
		hint: m.console_access_registration_invitation_only_hint
	},
	closed: {
		label: m.console_access_registration_closed,
		hint: m.console_access_registration_closed_hint
	}
};
