<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { m } from '#lib/paraglide/messages.js';
	import FileText from '@lucide/svelte/icons/file-text';
	import UserRound from '@lucide/svelte/icons/user-round';
	import { describeDocumentStatus } from '../session/document-status.ts';
	import { getStudioSession } from '../session/studio-session.svelte.ts';
	import { tooltip } from '../ui/tooltip.ts';

	const session = getStudioSession();

	let draft = $state<string | undefined>();

	const status = $derived(
		describeDocumentStatus({
			status: session.sync.status,
			revision: session.article?.revision,
			profile: session.profile,
			canBackUp: session.sync.canBackUp
		})
	);
	const kind = session.profile
		? { label: m.studio_document_kind_profile(), icon: UserRound }
		: { label: m.studio_element_article(), icon: FileText };
	const decisionNeeded = $derived(session.sync.status.kind === 'paused');
	const announcement = $derived(
		status.tone === 'attention' && session.sync.status.kind !== 'pending'
			? `${status.label}. ${status.detail}`
			: ''
	);
	const detailId = $props.id();

	function commit() {
		if (draft === undefined) return;
		session.renameTitle(draft);
		draft = undefined;
	}

	function handleKeydown(event: KeyboardEvent) {
		if (event.key === 'Enter') {
			event.preventDefault();
			(event.currentTarget as HTMLInputElement).blur();
		} else if (event.key === 'Escape') {
			draft = undefined;
			(event.currentTarget as HTMLInputElement).blur();
		}
	}
</script>

<div class="document-title">
	<span class="kind" {@attach tooltip({ label: m.studio_document_type(), detail: kind.label })}>
		<kind.icon class="studio-icon" aria-hidden="true" />
		<span class="visually-hidden">{kind.label}</span>
	</span>
	<input
		class="title"
		aria-label={m.studio_document_title()}
		value={draft ?? (session.title.text || m.studio_untitled())}
		readonly={!session.title.editable}
		spellcheck="false"
		{@attach tooltip(
			session.title.editable
				? m.studio_title_rename()
				: { label: m.studio_layer_title(), detail: m.studio_title_reason_formatting() }
		)}
		oninput={(event) => (draft = event.currentTarget.value)}
		onblur={commit}
		onkeydown={handleKeydown}
	/>
	{#if decisionNeeded}
		<button
			type="button"
			class={['status', status.tone]}
			aria-haspopup="dialog"
			{@attach tooltip({ label: status.label, detail: status.detail })}
			onclick={() => (session.draftDecisionOpen = true)}
		>
			<status.icon class="studio-icon" aria-hidden="true" />
			{status.label}
		</button>
	{:else}
		<!-- svelte-ignore a11y_no_noninteractive_tabindex -->
		<span
			class={['status', status.tone]}
			tabindex={status.tone === 'attention' ? 0 : undefined}
			aria-describedby={detailId}
			{@attach tooltip({ label: status.label, detail: status.detail })}
		>
			<status.icon class="studio-icon" aria-hidden="true" />
			{status.label}
		</span>
	{/if}
	<span id={detailId} class="visually-hidden">{status.detail}</span>
	<span class="visually-hidden" role="status">{announcement}</span>
</div>

<style>
	.document-title {
		display: flex;
		align-items: center;
		gap: var(--studio-gap-2);
		min-inline-size: 0;
	}

	.kind {
		display: inline-grid;
		flex: none;
		place-items: center;
		color: var(--studio-text-subtle);
	}

	.title {
		field-sizing: content;
		min-inline-size: 3rem;
		max-inline-size: 22rem;
		block-size: var(--studio-control-height);
		padding-inline: var(--studio-gap-3);
		border: 1px solid transparent;
		border-radius: var(--studio-radius);
		background: none;
		font-size: var(--studio-font-size-title);
		font-weight: var(--font-weight-semibold);
		text-overflow: ellipsis;
		outline: none;
	}

	.title:not([readonly]):hover {
		background-color: var(--studio-hover);
	}

	.title:not([readonly]):focus {
		border-color: var(--studio-accent);
		background-color: var(--studio-field);
	}

	.status {
		display: inline-flex;
		flex: none;
		align-items: center;
		gap: var(--studio-gap-2);
		padding-inline: var(--studio-gap-2);
		color: var(--studio-text-subtle);
		font-size: var(--studio-font-size-sm);
		white-space: nowrap;
	}

	button.status {
		block-size: var(--studio-control-height);
		border-radius: var(--studio-radius);
	}

	button.status:hover {
		background-color: var(--studio-hover);
		color: var(--studio-text);
	}

	.status :global(.studio-icon) {
		inline-size: var(--studio-icon-size-xs);
		block-size: var(--studio-icon-size-xs);
	}

	.attention {
		color: var(--studio-text-muted);
	}

	.attention :global(.studio-icon) {
		color: var(--studio-warning);
	}
</style>
