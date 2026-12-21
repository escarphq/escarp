// SPDX-License-Identifier: AGPL-3.0-only

import { m } from '#lib/paraglide/messages.js';

export type WizardStep = 'subject' | 'content' | 'reason' | 'review' | 'done';

export const WIZARD_STEPS: readonly { step: WizardStep; label: () => string }[] = [
	{ step: 'subject', label: m.console_redaction_step_subject },
	{ step: 'content', label: m.console_redaction_step_content },
	{ step: 'reason', label: m.console_redaction_step_reason },
	{ step: 'review', label: m.console_redaction_step_review },
	{ step: 'done', label: m.console_redaction_step_done }
];

export function describeWizardStep(current: WizardStep): string {
	return WIZARD_STEPS.find(({ step }) => step === current)?.label() ?? '';
}
