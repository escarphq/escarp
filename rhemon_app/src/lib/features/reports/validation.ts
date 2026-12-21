// SPDX-License-Identifier: AGPL-3.0-only

import { validateEmailAddress } from '#lib/features/auth/validation.ts';
import { m } from '#lib/paraglide/messages.js';
import type { ReportCategory } from './api.ts';
import type { ReportField } from './failures.ts';

export const MAX_ADDRESS_LENGTH = 2000;
export const MAX_DESCRIPTION_LENGTH = 5000;
export const MAX_DESCRIPTION_LINES = 100;

export const REPORT_CATEGORIES: readonly ReportCategory[] = [
	'copyright',
	'privacy',
	'personality_rights',
	'other'
];

export interface ReportValues {
	category: ReportCategory | null;
	targetUrl: string;
	description: string;
	contactEmail: string;
}

export type ReportFieldErrors = Partial<Record<ReportField, string>>;

export function validateReport(values: ReportValues): ReportFieldErrors {
	const errors: ReportFieldErrors = {};
	if (values.category === null) errors.category = m.report_category_missing();
	const addressError = validateAddress(values.targetUrl);
	if (addressError) errors.target_url = addressError;
	const descriptionError = validateDescription(values.description);
	if (descriptionError) errors.description = descriptionError;
	const emailError = validateEmailAddress(values.contactEmail);
	if (emailError) errors.contact_email = emailError;
	return errors;
}

export function readPrefilledAddress(location: URL): string {
	const value = location.searchParams.get('address');
	if (value === null || value.length > MAX_ADDRESS_LENGTH) return '';
	const address = URL.parse(value);
	return address?.origin === location.origin ? address.href : '';
}

function validateAddress(value: string): string | null {
	const trimmed = value.trim();
	if (trimmed.length === 0) return m.report_address_missing();
	const address = URL.parse(trimmed);
	const isWebAddress = address?.protocol === 'https:' || address?.protocol === 'http:';
	const hasCredentials = address !== null && (address.username !== '' || address.password !== '');
	const isAccepted = isWebAddress && !hasCredentials && trimmed.length <= MAX_ADDRESS_LENGTH;
	return isAccepted ? null : m.report_address_invalid();
}

function validateDescription(value: string): string | null {
	const trimmed = value.trim();
	if (trimmed.length === 0) return m.report_description_missing();
	if ([...trimmed].length > MAX_DESCRIPTION_LENGTH) {
		return m.auth_length_at_most({ max: MAX_DESCRIPTION_LENGTH });
	}
	if (trimmed.split(/\r?\n/).length > MAX_DESCRIPTION_LINES) {
		return m.report_description_too_many_lines({ max: MAX_DESCRIPTION_LINES });
	}
	return null;
}
