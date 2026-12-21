// SPDX-License-Identifier: AGPL-3.0-only

import { UNEXPECTED_RESPONSE, type ApiFailure, type ApiOutcome } from '#lib/api/client.ts';
import { generateUuidV7 } from '#lib/features/documents/ids.ts';
import {
	readArticleDryRun,
	readArticleResult,
	readProfileDryRun,
	readProfileResult,
	sendRedaction,
	type RedactionDryRun,
	type RedactionResult,
	type SendOutcome
} from './api.ts';
import {
	describeRedactionFailure,
	isExecutionUncertain,
	isIdConflict,
	needsFreshCheck,
	type RedactionProblem
} from './failures.ts';
import { buildDryRunPayload, buildExecutionPayload, type RedactionRequest } from './request.ts';

export type RunStatus = 'idle' | 'checking' | 'checked' | 'executing' | 'done';

export type PrepareRequest = () => Promise<ApiOutcome<RedactionRequest>>;

export interface CheckedRedaction {
	id: string;
	request: RedactionRequest;
	effect: RedactionDryRun;
}

interface RunDependencies {
	send: (payload: Record<string, unknown>) => Promise<SendOutcome>;
	createId: () => string;
}

const REJECTED_STATUSES: ReadonlySet<number> = new Set([400, 404, 409]);

function provesNothingRemoved(failure: ApiFailure): boolean {
	return failure.kind === 'error' && REJECTED_STATUSES.has(failure.status);
}

export class RedactionRun {
	status = $state<RunStatus>('idle');
	checked = $state.raw<CheckedRedaction | null>(null);
	result = $state.raw<RedactionResult | null>(null);
	problem = $state.raw<RedactionProblem | null>(null);
	notice = $state<string | null>(null);
	uncertain = $state(false);
	#send: RunDependencies['send'];
	#createId: RunDependencies['createId'];
	#attempt = 0;
	#id: string | null = null;
	#requestKey: string | null = null;
	#prepare: PrepareRequest | null = null;

	constructor({ send, createId }: Partial<RunDependencies> = {}) {
		this.#send = send ?? sendRedaction;
		this.#createId = createId ?? generateUuidV7;
	}

	get locked(): boolean {
		return this.status === 'executing' || this.uncertain;
	}

	async check(prepare: PrepareRequest): Promise<void> {
		if (this.locked) return;
		this.notice = null;
		await this.#runCheck(prepare);
	}

	async execute(): Promise<void> {
		const { checked } = this;
		if (checked === null || this.status !== 'checked') return;
		this.status = 'executing';
		this.problem = null;
		const outcome = await this.#send(
			buildExecutionPayload(checked.request, checked.id, checked.effect.digest)
		);
		if (!outcome.ok) {
			await this.#handleExecutionFailure(outcome.failure, outcome.sent);
			return;
		}
		const result = readResult(checked.request, outcome.body);
		if (result === null) {
			await this.#handleExecutionFailure(UNEXPECTED_RESPONSE, true);
			return;
		}
		this.uncertain = false;
		this.checked = null;
		this.result = result;
		this.status = 'done';
	}

	discard(): void {
		if (this.locked) return;
		this.#attempt += 1;
		this.status = 'idle';
		this.checked = null;
		this.problem = null;
		this.notice = null;
	}

	async #runCheck(prepare: PrepareRequest): Promise<void> {
		this.#attempt += 1;
		const attempt = this.#attempt;
		this.#prepare = prepare;
		this.checked = null;
		this.problem = null;
		this.status = 'checking';
		const prepared = await prepare();
		if (attempt !== this.#attempt) return;
		if (!prepared.ok) {
			this.#failCheck(prepared.failure);
			return;
		}
		const request = prepared.value;
		const id = this.#identify(request);
		const outcome = await this.#send(buildDryRunPayload(request, id));
		if (attempt !== this.#attempt) return;
		if (!outcome.ok) {
			this.#failCheck(outcome.failure);
			return;
		}
		const effect = readDryRun(request, outcome.body);
		if (effect === null) {
			this.#failCheck(UNEXPECTED_RESPONSE);
			return;
		}
		this.checked = { id, request, effect };
		this.status = 'checked';
	}

	#identify(request: RedactionRequest): string {
		const key = JSON.stringify(request);
		if (this.#id === null || this.#requestKey !== key) this.#id = this.#createId();
		this.#requestKey = key;
		return this.#id;
	}

	#failCheck(failure: ApiFailure): void {
		this.status = 'idle';
		this.problem = describeRedactionFailure(failure);
	}

	async #handleExecutionFailure(failure: ApiFailure, sent: boolean): Promise<void> {
		this.uncertain =
			(sent && (failure === UNEXPECTED_RESPONSE || isExecutionUncertain(failure))) ||
			(this.uncertain && !provesNothingRemoved(failure));
		if (needsFreshCheck(failure) && this.#prepare !== null) {
			if (isIdConflict(failure)) this.#id = null;
			this.notice = describeRedactionFailure(failure).message;
			await this.#runCheck(this.#prepare);
			return;
		}
		this.problem = describeRedactionFailure(failure);
		this.status = 'checked';
	}
}

function readDryRun(request: RedactionRequest, body: unknown): RedactionDryRun | null {
	return request.kind === 'article' ? readArticleDryRun(body) : readProfileDryRun(body);
}

function readResult(request: RedactionRequest, body: unknown): RedactionResult | null {
	return request.kind === 'article' ? readArticleResult(body) : readProfileResult(body);
}
