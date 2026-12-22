<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { onDestroy, onMount, tick } from 'svelte';
	import { goto, invalidateAll } from '$app/navigation';
	import Button from '#lib/components/ui/Button.svelte';
	import Notice from '#lib/components/ui/Notice.svelte';
	import TextField from '#lib/components/ui/TextField.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import { createArticleReference, resolveArticlePath, type ArticleAddress } from './address.ts';
	import { refreshArticleResponses, type RevisionInfo } from './api.ts';
	import { formatRevisionTimestamp } from './format.ts';
	import LicenceConsentField from './LicenceConsentField.svelte';
	import { loadLicenceConsent, type LicenceConsentState } from './licence.ts';
	import { MAX_RESTORE_SUMMARY_LENGTH, restoreRevision, type RestoreFailure } from './restore.ts';

	interface Props {
		address: ArticleAddress;
		revision: RevisionInfo;
		headRevisionId: string;
		onclose: () => void;
	}

	let { address, revision, headRevisionId, onclose }: Props = $props();

	const titleId = $props.id();
	const descriptionId = `${titleId}-description`;

	let dialog = $state<HTMLDialogElement>();
	let summary = $state('');
	let restoring = $state(false);
	let failure = $state<RestoreFailure | null>(null);
	let consent = $state<LicenceConsentState | null>(null);
	let consentChecked = $state(false);
	let consentError = $state<string>();
	let consentInput = $state<HTMLInputElement>();
	let mounted = true;

	const CONSENT_TIMEOUT_MS = 10_000;

	const date = $derived(formatRevisionTimestamp(revision.createdAt));

	onMount(() => {
		dialog?.showModal();
		void loadConsent();
	});

	$effect(() => {
		if (consentChecked) consentError = undefined;
	});

	async function loadConsent() {
		const result = await loadLicenceConsent(
			createArticleReference(address),
			AbortSignal.timeout(CONSENT_TIMEOUT_MS)
		);
		if (result.ok && mounted && !restoring && consent === null) consent = result.value;
	}

	function requireConsent(state: LicenceConsentState, message: string) {
		consent = state;
		consentChecked = false;
		consentError = message;
		void tick().then(() => consentInput?.focus());
	}

	onDestroy(() => {
		mounted = false;
	});

	function close() {
		if (!restoring) dialog?.close();
	}

	function keepOpenWhileRestoring() {
		if (restoring) {
			dialog?.showModal();
			return;
		}
		onclose();
	}

	async function submit(event: SubmitEvent) {
		event.preventDefault();
		if (restoring) return;
		if (consent?.required && !consentChecked) {
			requireConsent(consent, m.licence_consent_error());
			return;
		}
		restoring = true;
		failure = null;
		const reference = createArticleReference(address);
		const result = await restoreRevision({
			article: reference,
			revisionId: revision.id,
			baseRevisionId: headRevisionId,
			summary,
			licence: consent?.required && consentChecked ? consent.licence : undefined
		});
		if (result.ok) {
			await refreshArticleResponses(fetch, createArticleReference(result.article));
			if (mounted) await goto(resolveArticlePath(result.article), { invalidateAll: true });
			return;
		}
		if (result.failure.kind === 'consent') {
			restoring = false;
			requireConsent(result.failure.consent, result.failure.message);
			return;
		}
		if (result.failure.kind !== 'blocked') await refreshArticleResponses(fetch, reference);
		if (result.failure.kind === 'outdated' && mounted) await invalidateAll();
		restoring = false;
		failure = result.failure;
	}
</script>

<dialog
	bind:this={dialog}
	aria-labelledby={titleId}
	aria-describedby={descriptionId}
	onclose={keepOpenWhileRestoring}
	oncancel={(event) => {
		if (restoring) event.preventDefault();
	}}
>
	<form method="post" novalidate aria-busy={restoring} onsubmit={submit}>
		<h2 id={titleId}>{m.revision_restore_title()}</h2>
		<p id={descriptionId}>{m.revision_restore_explanation({ date })}</p>
		<dl class="selected">
			<div>
				<dt>{m.revision_restore_selected_date()}</dt>
				<dd><time datetime={revision.createdAt}>{date}</time></dd>
			</div>
			{#if revision.author}
				<div>
					<dt>{m.revision_restore_selected_author()}</dt>
					<dd>{revision.author.username}</dd>
				</div>
			{/if}
			<div>
				<dt>{m.revision_restore_selected_summary()}</dt>
				<dd>
					{revision.summaryRedacted
						? m.revision_summary_removed()
						: revision.summary || m.revision_no_summary()}
				</dd>
			</div>
		</dl>
		{#if revision.redactedAt}
			<p class="note">{m.revision_restore_redacted()}</p>
		{/if}
		{#if failure}
			<div role="alert">
				<Notice tone="danger" title={m.revision_restore_failed_title()}>
					<p>{failure.message}</p>
					{#if failure.kind !== 'blocked'}
						<p><a href={resolveArticlePath(address)}>{m.revision_notice_go_current()}</a></p>
					{/if}
				</Notice>
			</div>
		{/if}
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
			hint={m.revision_restore_summary_hint()}
			maxlength={MAX_RESTORE_SUMMARY_LENGTH}
		/>
		<div class="actions">
			<Button variant="secondary" onclick={close} disabled={restoring}>
				{m.revision_restore_cancel()}
			</Button>
			<Button type="submit" variant="primary" pending={restoring}>
				{restoring ? m.revision_restore_pending() : m.revision_restore_confirm()}
			</Button>
		</div>
	</form>
</dialog>

<style>
	dialog {
		inline-size: min(var(--size-dialog), 100vw - var(--space-6));
		max-inline-size: none;
		max-block-size: calc(100dvh - var(--space-6));
		margin: auto;
		padding: 0;
		border: var(--border-width-thin) solid var(--color-border);
		border-radius: var(--radius-lg);
		background-color: var(--color-surface);
		color: var(--color-text);
		box-shadow: var(--shadow-md);
		overflow-y: auto;
	}

	dialog::backdrop {
		background-color: var(--color-backdrop);
	}

	form {
		display: grid;
		gap: var(--space-4);
		padding: var(--space-5);
	}

	h2 {
		font-size: var(--font-size-xl);
	}

	p {
		line-height: var(--line-height-normal);
		overflow-wrap: anywhere;
	}

	.note {
		color: var(--color-text-muted);
		font-size: var(--font-size-sm);
	}

	.selected {
		display: grid;
		grid-template-columns: minmax(6rem, auto) minmax(0, 1fr);
		gap: var(--space-2) var(--space-4);
		padding-block-start: var(--space-3);
		border-block-start: var(--border-width-thin) solid var(--color-border);
		font-size: var(--font-size-sm);
	}

	.selected div {
		display: grid;
		grid-template-columns: subgrid;
		grid-column: 1 / -1;
	}

	dt {
		color: var(--color-text-muted);
	}

	dd {
		margin: 0;
		overflow-wrap: anywhere;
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
