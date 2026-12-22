// SPDX-License-Identifier: AGPL-3.0-only

import type { Admission, InstanceSettings } from '#lib/features/instance-access/instance.ts';
import type { SearchFailure } from '#lib/features/search/api.ts';

declare global {
	namespace App {
		interface Error {
			message: string;
			searchFailure?: SearchFailure;
		}
		interface Locals {
			instance: Promise<InstanceSettings | null>;
		}
		interface PageData {
			instance?: InstanceSettings | null;
			admission?: Admission | null;
		}
	}
}
