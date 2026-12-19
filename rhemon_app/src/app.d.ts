// SPDX-License-Identifier: AGPL-3.0-only

import type { SearchFailure } from '#lib/features/search/api.ts';

declare global {
	namespace App {
		interface Error {
			message: string;
			searchFailure?: SearchFailure;
		}
	}
}
