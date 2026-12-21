<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { tick } from 'svelte';
	import Button from '#lib/components/ui/Button.svelte';
	import Dialog from '#lib/components/ui/Dialog.svelte';
	import SelectField from '#lib/components/ui/SelectField.svelte';
	import TextArea from '#lib/components/ui/TextArea.svelte';
	import TextField from '#lib/components/ui/TextField.svelte';
	import FormAlert from '#lib/features/auth/FormAlert.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import { listReportHandlers, type Identity } from '../identities/api.ts';
	import {
		buildActionRequest,
		createActionValues,
		MAX_ASSIGNEE_CHARACTERS,
		MAX_NOTE_CHARACTERS,
		type ReportActionProblems
	} from './action-request.ts';
	import { describeActionProblem, REPORT_ACTION_TEXT } from './action-text.ts';
	import type { ReportActionDescriptor } from './actions.ts';
	import type { ReportEventRequest } from './api.ts';
	import { describeActionFailure, type ReportActionField } from './failures.ts';
	import { describeAffectedKind, describeDecision, describeUrgency } from './labels.ts';
	import type { ReportMutation } from './report-detail.svelte.ts';
	import { AFFECTED_KINDS, REPORT_DECISIONS, REPORT_URGENCIES, type ReportCase } from './types.ts';

	interface Props {
		action: ReportActionDescriptor;
		reportCase: ReportCase;
		send: (request: ReportEventRequest) => Promise<ReportMutation>;
		onrecorded: (message: string) => void;
		onoutdated: (message: string) => void;
	}

	let { action, reportCase, send, onrecorded, onoutdated }: Props = $props();

	const datalistId = $props.id();
	const text = $derived(REPORT_ACTION_TEXT[action.kind]);
	const urgencyOptions = $derived([
		{
			value: '',
			label:
				action.urgency === 'optional'
					? m.console_reports_keep_urgency()
					: m.console_reports_choose()
		},
		...REPORT_URGENCIES.map((value) => ({ value, label: describeUrgency(value) }))
	]);
	const decisionOptions = $derived([
		{ value: '', label: m.console_reports_choose() },
		...REPORT_DECISIONS.map((value) => ({ value, label: describeDecision(value) }))
	]);

	let values = $state(createInitialValues());
	let open = $state(false);
	let sending = $state(false);
	let confirming = $state<ReportEventRequest | null>(null);
	let problems = $state<ReportActionProblems>({});
	let failureMessage = $state<string | null>(null);
	let failureField = $state<ReportActionField | null>(null);
	let handlerStatus = $state<'idle' | 'loading' | 'ready' | 'failed'>('idle');
	let handlers = $state.raw<readonly Identity[]>([]);

	const assigneeHint = $derived.by(() => {
		if (handlerStatus === 'failed') return m.console_reports_field_assignee_unlisted();
		if (handlerStatus !== 'ready') return m.console_reports_field_assignee_hint();
		if (handlers.length === 0) return m.console_reports_field_assignee_none();
		return m.console_reports_field_assignee_suggested();
	});

	$effect(() => {
		if (open && action.assignee && handlerStatus === 'idle') void loadHandlers();
	});

	async function loadHandlers() {
		handlerStatus = 'loading';
		const outcome = await listReportHandlers();
		handlers = outcome.ok ? outcome.value : [];
		handlerStatus = outcome.ok ? 'ready' : 'failed';
	}

	function createInitialValues() {
		return createActionValues(reportCase.affected);
	}

	function fieldError(field: ReportActionField, problem: string | undefined): string | undefined {
		if (problem) return problem;
		return failureField === field ? (failureMessage ?? undefined) : undefined;
	}

	const noteError = $derived(
		fieldError('note', problems.note ? describeActionProblem(problems.note) : undefined)
	);
	const urgencyError = $derived(
		fieldError('urgency', problems.urgency ? describeActionProblem(problems.urgency) : undefined)
	);
	const decisionError = $derived(
		fieldError('decision', problems.decision ? describeActionProblem(problems.decision) : undefined)
	);
	const assigneeError = $derived(
		fieldError('assignee', problems.assignee ? describeActionProblem(problems.assignee) : undefined)
	);
	const generalFailure = $derived(failureField === null ? failureMessage : null);

	function submit(event: SubmitEvent) {
		event.preventDefault();
		if (sending) return;
		failureMessage = null;
		failureField = null;
		const outcome = buildActionRequest(action, values);
		if (!outcome.ok) {
			problems = outcome.problems;
			return;
		}
		problems = {};
		if (text.confirmTitle) {
			confirming = outcome.request;
			return;
		}
		void record(outcome.request);
	}

	async function record(request: ReportEventRequest): Promise<boolean> {
		sending = true;
		const result = await send(request);
		sending = false;
		if (result.ok) {
			onrecorded(text.recorded());
			await tick();
			values = createInitialValues();
			open = false;
			return true;
		}
		const failure = describeActionFailure(result.failure);
		if (failure.reload) {
			onoutdated(failure.message);
			return false;
		}
		failureMessage = failure.message;
		failureField = failure.field;
		return false;
	}

	async function confirm(close: () => void) {
		if (confirming === null) return;
		await record(confirming);
		close();
	}
</script>

<details bind:open class="action">
	<summary>{text.title()}</summary>
	<form method="post" novalidate aria-busy={sending} onsubmit={submit}>
		<p class="description">{text.description()}</p>
		{#if action.recordsOnly}
			<p class="records-only">{m.console_reports_records_only()}</p>
		{/if}
		{#if action.urgency}
			<SelectField
				label={m.console_reports_column_urgency()}
				options={urgencyOptions}
				bind:value={values.urgency}
				error={urgencyError}
			/>
		{/if}
		{#if action.decision}
			<SelectField
				label={m.console_reports_field_decision()}
				options={decisionOptions}
				bind:value={values.decision}
				error={decisionError}
			/>
		{/if}
		{#if action.assignee}
			<TextField
				label={m.console_reports_field_assignee()}
				bind:value={values.assignee}
				hint={assigneeHint}
				error={assigneeError}
				list={handlers.length > 0 ? `${datalistId}-handlers` : undefined}
				maxlength={MAX_ASSIGNEE_CHARACTERS}
				autocomplete="off"
				autocapitalize="none"
				spellcheck={false}
			/>
		{/if}
		{#if action.assignee && handlers.length > 0}
			<datalist id="{datalistId}-handlers">
				{#each handlers as handler (handler.id)}
					<option value={handler.username}>{handler.displayName}</option>
				{/each}
			</datalist>
		{/if}
		{#if action.affected}
			<fieldset>
				<legend>{m.console_reports_field_affected()}</legend>
				<p class="hint">{m.console_reports_field_affected_hint()}</p>
				{#each AFFECTED_KINDS as kind (kind)}
					<TextArea
						label={describeAffectedKind(kind)}
						bind:value={values.affected[kind]}
						rows={2}
						spellcheck={false}
						autocomplete="off"
						error={problems.affected?.kind === kind
							? describeActionProblem(problems.affected.problem)
							: failureField === 'affected'
								? (failureMessage ?? undefined)
								: undefined}
					/>
				{/each}
			</fieldset>
		{/if}
		<TextArea
			label={action.note === 'required'
				? m.console_reports_field_note_required()
				: m.console_reports_field_note_optional()}
			bind:value={values.note}
			hint={m.console_reports_field_note_hint({ max: MAX_NOTE_CHARACTERS })}
			error={noteError}
		/>
		{#if generalFailure}
			<FormAlert title={m.console_reports_action_failed()} message={generalFailure} />
		{/if}
		<div class="buttons">
			<Button type="submit" variant="primary" pending={sending}>
				{sending ? m.common_sending() : text.submit()}
			</Button>
		</div>
	</form>
</details>

{#if confirming && text.confirmTitle}
	<Dialog
		title={text.confirmTitle()}
		description={text.confirmText?.()}
		busy={sending}
		onclose={() => (confirming = null)}
	>
		{#snippet children(close: () => void)}
			<div class="buttons">
				<Button onclick={close} disabled={sending}>{m.console_reports_cancel()}</Button>
				<Button variant="primary" pending={sending} onclick={() => void confirm(close)}>
					{text.confirmSubmit?.() ?? text.submit()}
				</Button>
			</div>
		{/snippet}
	</Dialog>
{/if}

<style>
	.action {
		border-block-end: var(--border-width-thin) solid var(--color-border);
	}

	summary {
		padding-block: var(--space-3);
		font-weight: var(--font-weight-medium);
		cursor: pointer;
		overflow-wrap: anywhere;
	}

	form {
		display: grid;
		gap: var(--space-4);
		padding-block: var(--space-2) var(--space-4);
		max-inline-size: var(--measure-reading);
	}

	fieldset {
		display: grid;
		gap: var(--space-3);
		min-inline-size: 0;
		margin: 0;
		padding: 0;
		border: 0;
	}

	legend {
		padding: 0;
		font-weight: var(--font-weight-medium);
	}

	.description,
	.hint,
	.records-only {
		color: var(--color-text-muted);
		font-size: var(--font-size-sm);
	}

	.records-only {
		color: var(--color-text);
		font-weight: var(--font-weight-medium);
	}

	.buttons {
		display: flex;
		flex-wrap: wrap;
		justify-content: flex-end;
		gap: var(--space-2);
	}

	form .buttons {
		justify-content: flex-start;
	}
</style>
