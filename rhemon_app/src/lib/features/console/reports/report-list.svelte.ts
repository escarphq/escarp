// SPDX-License-Identifier: AGPL-3.0-only

import { SvelteSet } from 'svelte/reactivity';
import type { ApiFailure } from '#lib/api/client.ts';
import { loadReportCases } from './api.ts';
import type { ReportFilters } from './filters.ts';
import type { ReportCase } from './types.ts';

type ListStatus = 'loading' | 'ready' | 'failed';

export class ReportList {
	status = $state<ListStatus>('loading');
	cases = $state.raw<readonly ReportCase[]>([]);
	nextCursor = $state<string | null>(null);
	failure = $state.raw<ApiFailure | null>(null);
	loadingMore = $state(false);
	moreFailure = $state.raw<ApiFailure | null>(null);
	#generation = 0;
	#controller: AbortController | null = null;
	#filters: ReportFilters | null = null;
	#extended = false;

	async load(filters: ReportFilters, extended: boolean): Promise<void> {
		this.#controller?.abort();
		const controller = new AbortController();
		this.#controller = controller;
		const generation = ++this.#generation;
		this.#filters = filters;
		this.#extended = extended;
		this.status = 'loading';
		this.loadingMore = false;
		this.moreFailure = null;
		const result = await loadReportCases(filters, null, this.#extended, controller.signal);
		if (generation !== this.#generation) return;
		if (!result.ok) {
			this.failure = result.failure;
			this.status = 'failed';
			return;
		}
		this.cases = result.value.cases;
		this.nextCursor = result.value.nextCursor;
		this.failure = null;
		this.status = 'ready';
	}

	async loadMore(): Promise<void> {
		const cursor = this.nextCursor;
		if (cursor === null || this.loadingMore || this.#filters === null) return;
		const generation = this.#generation;
		this.loadingMore = true;
		this.moreFailure = null;
		const result = await loadReportCases(this.#filters, cursor, this.#extended);
		if (generation !== this.#generation) return;
		this.loadingMore = false;
		if (!result.ok) {
			this.moreFailure = result.failure;
			return;
		}
		const known = new SvelteSet(this.cases.map((reportCase) => reportCase.id));
		this.cases = [
			...this.cases,
			...result.value.cases.filter((reportCase) => !known.has(reportCase.id))
		];
		this.nextCursor = result.value.nextCursor;
	}

	stop(): void {
		this.#generation += 1;
		this.#controller?.abort();
	}
}
