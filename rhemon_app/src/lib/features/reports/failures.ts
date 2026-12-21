// SPDX-License-Identifier: AGPL-3.0-only

import type { ApiFailure } from '#lib/api/client.ts';
import { m } from '#lib/paraglide/messages.js';

export type ReportField = 'category' | 'target_url' | 'description' | 'contact_email';

export type ReportFailure =
	| { kind: 'field'; field: ReportField }
	| { kind: 'target' }
	| { kind: 'unavailable' }
	| { kind: 'general'; message: string };

const FIELDS: readonly ReportField[] = ['category', 'target_url', 'description', 'contact_email'];

export function describeReportFailure(failure: ApiFailure): ReportFailure {
	if (failure.kind === 'unreachable') return { kind: 'general', message: m.error_unreachable() };
	switch (failure.code) {
		case 'invalid_report': {
			if (failure.details?.field === 'target') return { kind: 'target' };
			const field = FIELDS.find((candidate) => candidate === failure.details?.field);
			return field ? { kind: 'field', field } : { kind: 'general', message: m.report_failed() };
		}
		case 'reports_unavailable':
			return { kind: 'unavailable' };
		case 'rate_limited':
			return { kind: 'general', message: m.report_failed_rate_limited() };
		case 'service_busy':
			return { kind: 'general', message: m.report_failed_busy() };
		default:
			return { kind: 'general', message: m.report_failed() };
	}
}
