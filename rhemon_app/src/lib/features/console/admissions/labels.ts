// SPDX-License-Identifier: AGPL-3.0-only

import { m } from '#lib/paraglide/messages.js';
import type { AdmissionSource } from './api.ts';

const SOURCE_LABELS: Record<AdmissionSource, () => string> = {
	invitation: m.console_admissions_source_invitation,
	administrator: m.console_admissions_source_administrator,
	command_line: m.console_admissions_source_command_line
};

export function describeAdmissionSource(source: AdmissionSource): string {
	return SOURCE_LABELS[source]();
}
