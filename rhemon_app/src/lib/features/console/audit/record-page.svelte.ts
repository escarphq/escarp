// SPDX-License-Identifier: AGPL-3.0-only

import type { ApiFailure, ApiOutcome } from '#lib/api/client.ts';

export class RecordPage<Page> {
	page = $state.raw<Page | null>(null);
	failure = $state.raw<ApiFailure | null>(null);
	loading = $state(false);
	#request = 0;

	async load(request: () => Promise<ApiOutcome<Page>>): Promise<void> {
		this.#request += 1;
		const current = this.#request;
		this.loading = true;
		const outcome = await request();
		if (current !== this.#request) return;
		this.page = outcome.ok ? outcome.value : null;
		this.failure = outcome.ok ? null : outcome.failure;
		this.loading = false;
	}
}
