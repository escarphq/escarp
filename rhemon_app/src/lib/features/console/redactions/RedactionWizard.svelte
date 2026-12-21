<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { tick, untrack } from 'svelte';
	import type { ApiOutcome } from '#lib/api/client.ts';
	import Button from '#lib/components/ui/Button.svelte';
	import Notice from '#lib/components/ui/Notice.svelte';
	import { focusElement, focusFirstInvalidField } from '#lib/features/auth/focus.ts';
	import FormAlert from '#lib/features/auth/FormAlert.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import { getConsoleAccess } from '../console-access.svelte.ts';
	import ConsolePanel from '../ConsolePanel.svelte';
	import ArticleContentStep from './ArticleContentStep.svelte';
	import { loadArticleHistory } from './article-history.ts';
	import ArticleReview from './ArticleReview.svelte';
	import type { RedactionCategory } from './categories.ts';
	import ConfirmRemoval from './ConfirmRemoval.svelte';
	import ProfileContentStep from './ProfileContentStep.svelte';
	import ProfileReview from './ProfileReview.svelte';
	import ReasonStep from './ReasonStep.svelte';
	import { RedactionRun } from './redaction-run.svelte.ts';
	import RedactionOutcome from './RedactionOutcome.svelte';
	import type { RedactionRequest } from './request.ts';
	import { describeWizardStep, type WizardStep } from './steps.ts';
	import type { RedactionSubject } from './subject.ts';
	import SubjectStep from './SubjectStep.svelte';
	import {
		describeCaseReferenceError,
		validateArticleSelection,
		validateProfileSelection,
		type SelectionProblem
	} from './validation.ts';
	import WizardProgress from './WizardProgress.svelte';

	interface Props {
		articleId?: string | null;
		initialCaseReference?: string;
	}

	let { articleId = null, initialCaseReference = '' }: Props = $props();

	const REDACT_PERMISSION = 'content.redact';
	const MEDIA_PERMISSION = 'media.remove';

	const access = getConsoleAccess();
	const run = new RedactionRun();

	let step = $state<WizardStep>('subject');
	let subject = $state.raw<RedactionSubject | null>(null);
	let startedArticleId = $derived(articleId);
	let category = $state<RedactionCategory | null>(null);
	let caseReference = $state(untrack(() => initialCaseReference));
	let categoryError = $state<string>();
	let caseReferenceError = $state<string>();
	let selectionProblem = $state.raw<SelectionProblem | null>(null);
	let heading = $state<HTMLElement>();
	let form = $state<HTMLFormElement>();

	const canRemoveMedia = $derived(access.can(MEDIA_PERMISSION));

	async function goTo(next: WizardStep) {
		step = next;
		await focusElement(() => heading);
	}

	function selectSubject(selected: RedactionSubject) {
		subject = selected;
		selectionProblem = null;
		void goTo('content');
	}

	function validateSelection(selected: RedactionSubject): SelectionProblem | null {
		return selected.kind === 'article'
			? validateArticleSelection(selected.selection, selected.history)
			: validateProfileSelection(selected.selection);
	}

	function confirmSelection() {
		if (subject === null) return;
		selectionProblem = validateSelection(subject);
		if (selectionProblem === null) void goTo('reason');
	}

	async function confirmReason(event: SubmitEvent) {
		event.preventDefault();
		const reference = caseReference.trim();
		caseReference = reference;
		categoryError = category === null ? m.console_redaction_category_missing() : undefined;
		caseReferenceError = describeCaseReferenceError(reference);
		if (categoryError) {
			await tick();
			form?.querySelector<HTMLElement>('input[type="radio"]')?.focus();
		} else if (caseReferenceError) {
			await focusFirstInvalidField(form);
		} else {
			void run.check(prepareRequest);
			await goTo('review');
		}
	}

	async function prepareRequest(): Promise<ApiOutcome<RedactionRequest>> {
		if (subject === null || category === null) throw new Error('The removal is incomplete');
		if (subject.kind === 'profile') {
			const { username } = subject.profile;
			const targets = subject.selection.toTargets();
			return { ok: true, value: { kind: 'profile', username, category, caseReference, targets } };
		}
		const { selection } = subject;
		const history = await loadArticleHistory(subject.history.articleId);
		if (!history.ok) return history;
		subject = { ...subject, history: history.value };
		return {
			ok: true,
			value: {
				kind: 'article',
				articleId: history.value.articleId,
				category,
				caseReference,
				targets: selection.toTargets(history.value)
			}
		};
	}

	async function returnTo(target: WizardStep) {
		run.discard();
		await goTo(target);
	}

	async function checkAgain() {
		await run.check(prepareRequest);
	}

	async function execute() {
		await run.execute();
		if (run.status === 'done') await goTo('done');
	}

	function returnToSubject() {
		startedArticleId = null;
		subject = null;
		void goTo('subject');
	}

	function warnBeforeLeaving(event: BeforeUnloadEvent) {
		if (run.locked) event.preventDefault();
	}
</script>

<svelte:window onbeforeunload={warnBeforeLeaving} />

<ConsolePanel title={m.console_redaction_new()} description={m.console_redaction_new_description()}>
	{#if !access.can(REDACT_PERMISSION)}
		<Notice title={m.console_denied_title()}>{m.console_denied_text()}</Notice>
	{:else}
		<WizardProgress current={step} />
		<h3 tabindex="-1" bind:this={heading}>{describeWizardStep(step)}</h3>

		{#if step === 'subject'}
			<SubjectStep articleId={startedArticleId} onselect={selectSubject} />
		{:else if step === 'content' && subject}
			{#if subject.kind === 'article'}
				<ArticleContentStep
					history={subject.history}
					selection={subject.selection}
					problem={selectionProblem}
					{canRemoveMedia}
				/>
			{:else}
				<ProfileContentStep {subject} problem={selectionProblem} />
			{/if}
			<div class="actions">
				<Button variant="quiet" onclick={returnToSubject}>
					{m.console_redaction_change_subject()}
				</Button>
				<Button variant="primary" onclick={confirmSelection}>{m.console_redaction_next()}</Button>
			</div>
		{:else if step === 'reason'}
			<form method="post" novalidate bind:this={form} onsubmit={confirmReason}>
				<ReasonStep bind:category bind:caseReference {categoryError} {caseReferenceError} />
				<div class="actions">
					<Button variant="quiet" onclick={() => void goTo('content')}>
						{m.console_redaction_back()}
					</Button>
					<Button type="submit" variant="primary">{m.console_redaction_check()}</Button>
				</div>
			</form>
		{:else if step === 'review' && subject}
			<div class="notices" aria-live="polite">
				{#if run.notice}
					<Notice title={m.console_redaction_check_repeated()}>{run.notice}</Notice>
				{/if}
				{#if run.status === 'checking'}
					<p class="status">{m.console_redaction_checking()}</p>
				{:else if run.status === 'checked' && !run.uncertain}
					<p class="status">{m.console_redaction_checked()}</p>
				{/if}
			</div>
			{#if run.problem}
				<FormAlert
					title={run.checked
						? m.console_redaction_execute_failed()
						: m.console_redaction_check_failed()}
					message={run.problem.message}
				/>
			{/if}
			{#if run.checked}
				{@const { effect, request, id } = run.checked}
				{#if effect.kind === 'article' && request.kind === 'article' && subject.kind === 'article'}
					<ArticleReview
						{effect}
						targets={request.targets}
						history={subject.history}
						selection={subject.selection}
						canRemoveMedia={canRemoveMedia && !run.locked}
						onadjust={() => void checkAgain()}
					/>
				{:else if effect.kind === 'profile' && request.kind === 'profile' && subject.kind === 'profile'}
					<ProfileReview {effect} targets={request.targets} {subject} />
				{/if}
				{#key `${id}:${effect.digest}`}
					<ConfirmRemoval
						caseReference={request.caseReference}
						executing={run.status === 'executing'}
						uncertain={run.uncertain}
						onconfirm={() => void execute()}
					/>
				{/key}
			{/if}
			{#if !run.locked && run.status !== 'checking'}
				<div class="actions">
					<Button variant="quiet" onclick={() => void returnTo('reason')}>
						{m.console_redaction_change_reason()}
					</Button>
					<Button onclick={() => void returnTo('content')}>
						{m.console_redaction_change_content()}
					</Button>
					{#if !run.checked}
						<Button variant="primary" onclick={() => void checkAgain()}>
							{m.console_redaction_check_again()}
						</Button>
					{/if}
				</div>
			{/if}
		{:else if step === 'done' && run.result}
			<RedactionOutcome result={run.result} {caseReference} />
		{/if}
	{/if}
</ConsolePanel>

<style>
	h3 {
		font-size: var(--font-size-lg);
	}

	h3:focus {
		outline: none;
	}

	form {
		display: grid;
		gap: var(--space-5);
	}

	.actions {
		display: flex;
		flex-wrap: wrap;
		justify-content: flex-end;
		gap: var(--space-2);
		padding-block-start: var(--space-4);
		border-block-start: var(--border-width-thin) solid var(--color-border);
	}

	.notices {
		display: grid;
		gap: var(--space-3);
	}

	.notices:empty {
		position: absolute;
	}

	.status {
		color: var(--color-text-muted);
	}
</style>
