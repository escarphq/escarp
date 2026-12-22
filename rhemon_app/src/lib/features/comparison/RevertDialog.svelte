<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { onDestroy, onMount, tick } from 'svelte';
	import { SvelteSet } from 'svelte/reactivity';
	import { goto } from '$app/navigation';
	import Button from '#lib/components/ui/Button.svelte';
	import Dialog from '#lib/components/ui/Dialog.svelte';
	import TextField from '#lib/components/ui/TextField.svelte';
	import LoadFailure from '#lib/features/account-settings/LoadFailure.svelte';
	import { createArticleReference, resolveArticlePath } from '#lib/features/articles/address.ts';
	import { refreshArticleResponses } from '#lib/features/articles/api.ts';
	import LicenceConsentField from '#lib/features/articles/LicenceConsentField.svelte';
	import { loadLicenceConsent, type LicenceConsentState } from '#lib/features/articles/licence.ts';
	import FormAlert from '#lib/features/auth/FormAlert.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import type { Comparison } from './api.ts';
	import {
		describeRevertFailure,
		loadRevertPreview,
		MAX_REVERT_SUMMARY_LENGTH,
		publishRevert,
		type RevertConflicts,
		type RevertFailure,
		type RevertPreview
	} from './revert.ts';
	import RevertChoices from './RevertChoices.svelte';

	interface Props {
		comparison: Comparison;
		onclose: () => void;
	}

	let { comparison, onclose }: Props = $props();

	const CONSENT_TIMEOUT_MS = 10_000;
	const NO_CONFLICTS: RevertConflicts = new Map();

	const selected = new SvelteSet<string>();

	let preview = $state.raw<RevertPreview | null>(null);
	let loadError = $state<string | null>(null);
	let publishing = $state(false);
	let failureMessage = $state<string | null>(null);
	let conflicts = $state.raw(NO_CONFLICTS);
	let selectionError = $state<string>();
	let selectionInput = $state<HTMLInputElement>();
	let summary = $state('');
	let consent = $state<LicenceConsentState | null>(null);
	let consentChecked = $state(false);
	let consentError = $state<string>();
	let consentInput = $state<HTMLInputElement>();
	let mounted = true;

	const reference = $derived(createArticleReference(comparison.article));
	const canRevert = $derived(
		preview?.changes.some(({ status }) => status === 'applicable') ?? false
	);

	onMount(() => {
		void openPreview();
		void loadConsent();
	});

	onDestroy(() => {
		mounted = false;
	});

	$effect(() => {
		if (consentChecked) consentError = undefined;
	});

	$effect(() => {
		if (selected.size > 0) selectionError = undefined;
	});

	async function openPreview() {
		loadError = null;
		const loaded = await loadPreview();
		if (!loaded) return;
		selectChanges(loaded, () => true);
		await tick();
		selectionInput?.focus();
	}

	async function reloadPreview() {
		const previous = new Set(selected);
		const loaded = await loadPreview();
		if (loaded) selectChanges(loaded, (id) => previous.has(id));
	}

	async function loadPreview(): Promise<RevertPreview | null> {
		const result = await loadRevertPreview(reference, comparison.to.id);
		if (result.ok) {
			preview = result.value;
			return result.value;
		}
		preview = null;
		loadError = describeRevertFailure(result.failure).message;
		return null;
	}

	function selectChanges({ changes }: RevertPreview, isWanted: (id: string) => boolean) {
		selected.clear();
		for (const { id, status } of changes) {
			if (status === 'applicable' && isWanted(id)) selected.add(id);
		}
	}

	async function loadConsent() {
		const result = await loadLicenceConsent(reference, AbortSignal.timeout(CONSENT_TIMEOUT_MS));
		if (result.ok && !publishing && consent === null) consent = result.value;
	}

	function requireConsent(state: LicenceConsentState, message: string) {
		consent = state;
		consentChecked = false;
		consentError = message;
		void tick().then(() => consentInput?.focus());
	}

	async function submit(event: SubmitEvent) {
		event.preventDefault();
		if (publishing || preview === null) return;
		if (selected.size === 0) {
			selectionError = m.comparison_revert_error_selection();
			void tick().then(() => selectionInput?.focus());
			return;
		}
		if (consent?.required && !consentChecked) {
			requireConsent(consent, m.licence_consent_error());
			return;
		}
		publishing = true;
		failureMessage = null;
		conflicts = NO_CONFLICTS;
		const result = await publishRevert({
			article: reference,
			revisionId: comparison.to.id,
			baseRevisionId: preview.baseRevisionId,
			changeIds: [...selected],
			summary,
			licence: consent?.required && consentChecked ? consent.licence : undefined
		});
		if (result.ok) {
			await refreshArticleResponses(fetch, createArticleReference(result.article));
			if (mounted) await goto(resolveArticlePath(result.article), { invalidateAll: true });
			return;
		}
		await showFailure(result.failure);
		publishing = false;
	}

	async function showFailure(failure: RevertFailure) {
		if (failure.kind === 'consent') {
			requireConsent(failure.consent, failure.message);
			return;
		}
		if (failure.kind === 'outdated') {
			await refreshArticleResponses(fetch, reference);
			await reloadPreview();
		}
		if (failure.kind === 'conflict') {
			conflicts = failure.conflicts;
			for (const id of conflicts.keys()) selected.delete(id);
		}
		failureMessage = failure.message;
	}
</script>

<Dialog
	title={m.comparison_revert_title()}
	description={m.comparison_revert_dialog_explanation()}
	busy={publishing}
	{onclose}
>
	{#snippet children(close)}
		<form method="post" novalidate onsubmit={submit}>
			{#if failureMessage}
				<FormAlert title={m.comparison_revert_failed_title()} message={failureMessage} />
			{/if}
			{#if loadError}
				<LoadFailure
					title={m.comparison_revert_load_failed()}
					message={loadError}
					onretry={openPreview}
				/>
			{:else if preview === null}
				<p role="status">{m.comparison_revert_loading()}</p>
			{:else}
				{#if !canRevert}
					<p class="none">{m.comparison_revert_none()}</p>
				{/if}
				<RevertChoices
					{preview}
					changes={comparison.changes}
					language={comparison.article.language}
					{selected}
					{conflicts}
					error={selectionError}
					bind:firstInput={selectionInput}
				/>
				{#if canRevert}
					{#if consent?.required}
						<LicenceConsentField
							state={consent}
							variant="article"
							bind:checked={consentChecked}
							bind:input={consentInput}
							error={consentError}
						/>
					{/if}
					<TextField
						label={m.revision_restore_summary_label()}
						name="summary"
						bind:value={summary}
						hint={m.comparison_revert_summary_hint()}
						maxlength={MAX_REVERT_SUMMARY_LENGTH}
					/>
				{/if}
			{/if}
			<div class="actions">
				<Button onclick={close} disabled={publishing}>{m.revision_restore_cancel()}</Button>
				{#if canRevert}
					<Button type="submit" variant="primary" pending={publishing}>
						{publishing
							? m.comparison_revert_pending()
							: m.comparison_revert_confirm({ count: selected.size })}
					</Button>
				{/if}
			</div>
		</form>
	{/snippet}
</Dialog>

<style>
	form {
		display: grid;
		grid-template-columns: minmax(0, 1fr);
		gap: var(--space-4);
	}

	.none {
		font-weight: var(--font-weight-medium);
	}

	.actions {
		position: sticky;
		inset-block-end: 0;
		display: flex;
		flex-wrap: wrap;
		justify-content: flex-end;
		gap: var(--space-2);
		margin-inline: calc(-1 * var(--space-5));
		margin-block-end: calc(-1 * var(--space-5));
		padding: var(--space-3) var(--space-5);
		border-block-start: var(--border-width-thin) solid var(--color-border);
		background-color: var(--color-surface);
	}
</style>
