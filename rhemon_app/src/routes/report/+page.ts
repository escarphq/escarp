// SPDX-License-Identifier: AGPL-3.0-only

import { loadReportContact } from '#lib/features/reports/api.ts';
import { readPrefilledAddress, readPrefilledTarget } from '#lib/features/reports/validation.ts';
import type { PageLoadEvent } from './$types';

export async function load({ url, fetch }: PageLoadEvent) {
	return {
		contact: await loadReportContact(fetch, url),
		address: readPrefilledAddress(url),
		target: readPrefilledTarget(url)
	};
}
