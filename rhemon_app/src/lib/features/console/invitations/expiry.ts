// SPDX-License-Identifier: AGPL-3.0-only

import { m } from '#lib/paraglide/messages.js';
import { PRESET_DAYS, type Duration } from '../notice/end-time.ts';

export const INVITATION_PRESETS = ['days_7', 'days_30', 'days_90'] as const;
export const DEFAULT_INVITATION_VALIDITY: Duration = 'days_30';

export function listValidityOptions(): { value: Duration; label: string }[] {
	return [
		...INVITATION_PRESETS.map((preset) => ({
			value: preset,
			label: m.console_notice_days({ count: PRESET_DAYS[preset] })
		})),
		{ value: 'exact', label: m.console_notice_exact() },
		{ value: 'unlimited', label: m.console_invitations_validity_unlimited() }
	];
}
