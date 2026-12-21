// SPDX-License-Identifier: AGPL-3.0-only

import type { ApiFailure } from '#lib/api/client.ts';
import { addReportEvent, deleteReportCaseFile, loadReportCase } from './api.ts';
import type { ReportEventRequest } from './api.ts';
import type { ReportCaseDetail } from './types.ts';

type DetailStatus = 'loading' | 'ready' | 'failed';

export type ReportMutation = { ok: true } | { ok: false; failure: ApiFailure };

export class ReportDetail {
	status = $state<DetailStatus>('loading');
	detail = $state.raw<ReportCaseDetail | null>(null);
	failure = $state.raw<ApiFailure | null>(null);
	busy = $state(false);
	#generation = 0;
	#controller: AbortController | null = null;

	async load(reference: string): Promise<void> {
		this.#controller?.abort();
		const controller = new AbortController();
		this.#controller = controller;
		const generation = ++this.#generation;
		this.status = 'loading';
		this.detail = null;
		const result = await loadReportCase(reference, controller.signal);
		if (generation !== this.#generation) return;
		if (!result.ok) {
			this.failure = result.failure;
			this.status = 'failed';
			return;
		}
		this.detail = result.value;
		this.failure = null;
		this.status = 'ready';
	}

	async reload(reference: string): Promise<void> {
		const generation = ++this.#generation;
		const result = await loadReportCase(reference);
		if (generation !== this.#generation) return;
		if (!result.ok) {
			this.failure = result.failure;
			this.status = 'failed';
			return;
		}
		this.detail = result.value;
		this.status = 'ready';
	}

	async record(reference: string, request: ReportEventRequest): Promise<ReportMutation> {
		this.busy = true;
		const result = await addReportEvent(reference, request);
		this.busy = false;
		if (!result.ok) return result;
		const current = this.detail;
		if (current !== null) {
			this.detail = {
				case: result.value.case,
				caseFile: current.caseFile,
				events: [...current.events, result.value.event]
			};
		}
		return { ok: true };
	}

	async deleteCaseFile(reference: string): Promise<ReportMutation> {
		this.busy = true;
		const result = await deleteReportCaseFile(reference);
		this.busy = false;
		if (!result.ok) return result;
		await this.reload(reference);
		return { ok: true };
	}

	stop(): void {
		this.#generation += 1;
		this.#controller?.abort();
	}
}
