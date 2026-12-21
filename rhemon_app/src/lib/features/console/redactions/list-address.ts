// SPDX-License-Identifier: AGPL-3.0-only

import { isCaseReference } from './request.ts';

const LIST_PATH = '/console/redactions';

type ListAddress = typeof LIST_PATH | `${typeof LIST_PATH}?${string}`;
type WizardAddress = `${typeof LIST_PATH}/new?${string}`;
const CASE_REFERENCE_PARAMETER = 'case_reference';

export interface CaseReferenceFilter {
	text: string;
	valid: boolean;
}

export function readCaseReferenceFilter(
	parameters: Pick<URLSearchParams, 'get'>
): CaseReferenceFilter | null {
	const text = parameters.get(CASE_REFERENCE_PARAMETER)?.trim() ?? '';
	return text === '' ? null : { text, valid: isCaseReference(text) };
}

export function createListAddress(
	caseReference: string | null,
	before: string | null
): ListAddress {
	const query = new URLSearchParams();
	if (caseReference !== null) query.set(CASE_REFERENCE_PARAMETER, caseReference);
	if (before !== null) query.set('before', before);
	const text = query.toString();
	return text === '' ? LIST_PATH : `${LIST_PATH}?${text}`;
}

export function createWizardAddress(
	articleId: string,
	caseReference: string | null
): WizardAddress {
	const query = new URLSearchParams({ article: articleId });
	if (caseReference !== null && isCaseReference(caseReference)) {
		query.set(CASE_REFERENCE_PARAMETER, caseReference);
	}
	return `${LIST_PATH}/new?${query.toString()}`;
}
