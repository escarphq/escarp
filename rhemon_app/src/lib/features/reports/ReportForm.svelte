<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { onMount, tick, untrack } from 'svelte';
	import Button from '#lib/components/ui/Button.svelte';
	import TextArea from '#lib/components/ui/TextArea.svelte';
	import TextField from '#lib/components/ui/TextField.svelte';
	import { focusFirstInvalidField } from '#lib/features/auth/focus.ts';
	import FormAlert from '#lib/features/auth/FormAlert.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import { submitReport, type ReportCategory, type ReportTarget } from './api.ts';
	import { describeReportFailure, type ReportField } from './failures.ts';
	import {
		MAX_ADDRESS_LENGTH,
		MAX_DESCRIPTION_LENGTH,
		REPORT_CATEGORIES,
		validateReport,
		type ReportFieldErrors
	} from './validation.ts';

	interface Props {
		address: string;
		target: ReportTarget | null;
		onunavailable: () => void;
	}

	let { address, target, onunavailable }: Props = $props();

	const categoryErrorId = $props.id();
	const CATEGORY_LABELS: Record<ReportCategory, () => string> = {
		copyright: m.report_category_copyright,
		privacy: m.report_category_privacy,
		personality_rights: m.report_category_personality_rights,
		other: m.report_category_other
	};
	const CATEGORY_HINTS: Record<ReportCategory, () => string> = {
		copyright: m.report_category_copyright_hint,
		privacy: m.report_category_privacy_hint,
		personality_rights: m.report_category_personality_rights_hint,
		other: m.report_category_other_hint
	};

	let form = $state<HTMLFormElement>();
	let category = $state<ReportCategory | null>(null);
	let targetUrl = $state(untrack(() => address));
	let description = $state('');
	let contactEmail = $state('');
	let errors = $state<ReportFieldErrors>({});
	let formError = $state<string | null>(null);
	let interactive = $state(false);
	let submitting = $state(false);
	let caseReference = $state<string | null>(null);
	let confirmationHeading = $state<HTMLElement>();
	let targetRejected = $state(false);

	const sentTarget = $derived(
		targetRejected || targetUrl.trim() !== address.trim() ? null : target
	);

	onMount(() => {
		interactive = true;
	});

	function clearError(field: ReportField) {
		if (errors[field]) errors = { ...errors, [field]: undefined };
	}

	async function focusFirstInvalid() {
		await tick();
		if (errors.category) form?.querySelector<HTMLElement>('input[type="radio"]')?.focus();
		else await focusFirstInvalidField(form);
	}

	async function submit(event: SubmitEvent) {
		event.preventDefault();
		if (submitting) return;

		formError = null;
		errors = validateReport({ category, targetUrl, description, contactEmail });
		if (Object.values(errors).some(Boolean) || category === null) {
			await focusFirstInvalid();
			return;
		}

		submitting = true;
		const result = await submitReport({
			category,
			targetUrl: targetUrl.trim(),
			description: description.trim(),
			contactEmail: contactEmail.trim(),
			...(sentTarget ? { target: sentTarget } : {})
		});
		submitting = false;

		if (result.ok) {
			caseReference = result.value;
			await tick();
			confirmationHeading?.focus();
			return;
		}
		const failure = describeReportFailure(result.failure);
		if (failure.kind === 'unavailable') {
			onunavailable();
		} else if (failure.kind === 'target') {
			targetRejected = true;
			formError = m.report_target_rejected();
		} else if (failure.kind === 'field') {
			errors = { [failure.field]: m.report_field_rejected() };
			await focusFirstInvalid();
		} else {
			formError = failure.message;
		}
	}
</script>

{#if caseReference}
	<div class="confirmation">
		<h3 tabindex="-1" bind:this={confirmationHeading}>{m.report_sent_title()}</h3>
		<p>{m.report_sent_reference({ reference: caseReference })}</p>
		<p>{m.report_sent_no_email()}</p>
	</div>
{:else}
	<form method="post" novalidate aria-busy={submitting} bind:this={form} onsubmit={submit}>
		{#if formError}
			<FormAlert title={m.report_failed_title()} message={formError} />
		{/if}

		{#if sentTarget}
			<p class="target">
				{sentTarget.type === 'comment' ? m.report_target_comment() : m.report_target_linked()}
			</p>
		{/if}

		<fieldset aria-describedby={errors.category ? categoryErrorId : undefined}>
			<legend>{m.report_category_legend()}</legend>
			{#each REPORT_CATEGORIES as option (option)}
				<label class="option">
					<input
						type="radio"
						name="category"
						value={option}
						checked={category === option}
						onchange={() => {
							category = option;
							clearError('category');
						}}
					/>
					<span>
						<span class="option-label">{CATEGORY_LABELS[option]()}</span>
						<span class="option-hint">{CATEGORY_HINTS[option]()}</span>
					</span>
				</label>
			{/each}
			{#if errors.category}
				<p id={categoryErrorId} class="error">
					<span class="error-cue">{m.field_error_cue()}</span>
					{errors.category}
				</p>
			{/if}
		</fieldset>

		<TextField
			label={m.report_address_label()}
			name="target_url"
			type="url"
			bind:value={targetUrl}
			hint={m.report_address_hint()}
			error={errors.target_url}
			maxlength={MAX_ADDRESS_LENGTH}
			autocomplete="off"
			spellcheck="false"
			required
			oninput={() => clearError('target_url')}
		/>

		<TextArea
			label={m.report_description_label()}
			name="description"
			bind:value={description}
			hint={m.report_description_hint({ max: MAX_DESCRIPTION_LENGTH })}
			error={errors.description}
			rows={8}
			required
			oninput={() => clearError('description')}
		/>

		<TextField
			label={m.report_email_label()}
			name="contact_email"
			type="email"
			bind:value={contactEmail}
			hint={m.report_email_hint()}
			error={errors.contact_email}
			autocomplete="email"
			spellcheck="false"
			required
			oninput={() => clearError('contact_email')}
		/>

		<p class="privacy">{m.report_privacy_note()}</p>

		<div class="actions">
			<Button type="submit" variant="primary" disabled={!interactive} pending={submitting}>
				{submitting ? m.common_sending() : m.report_submit()}
			</Button>
		</div>
	</form>
{/if}

<style>
	form {
		display: grid;
		gap: var(--space-5);
	}

	fieldset {
		display: grid;
		gap: var(--space-3);
		min-inline-size: 0;
		margin: 0;
		padding: 0;
		border: none;
	}

	legend {
		margin-block-end: var(--space-2);
		padding: 0;
		font-weight: var(--font-weight-medium);
	}

	.option {
		display: flex;
		align-items: flex-start;
		gap: var(--space-3);
		min-block-size: var(--size-control-sm);
	}

	.option input {
		flex: none;
		margin-block-start: var(--space-1);
	}

	.option span {
		display: grid;
		overflow-wrap: anywhere;
	}

	.option-label {
		font-weight: var(--font-weight-medium);
	}

	.option-hint {
		color: var(--color-text-muted);
		font-size: var(--font-size-sm);
	}

	.error {
		color: var(--color-danger);
		font-size: var(--font-size-sm);
	}

	.error-cue {
		font-weight: var(--font-weight-semibold);
	}

	.target {
		font-size: var(--font-size-sm);
		font-weight: var(--font-weight-medium);
	}

	.privacy {
		color: var(--color-text-muted);
		font-size: var(--font-size-sm);
	}

	.confirmation {
		display: grid;
		gap: var(--space-2);
		font-family: var(--font-family-reading);
		font-size: var(--font-size-reading);
		line-height: var(--line-height-reading);
	}

	h3 {
		font-family: var(--font-family-sans);
		font-size: var(--font-size-md);
		line-height: var(--line-height-normal);
	}

	h3:focus {
		outline: none;
	}
</style>
