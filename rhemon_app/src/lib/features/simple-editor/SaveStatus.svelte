<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { describeDocumentStatus } from '#lib/features/studio/session/document-status.ts';
	import { tooltip } from '#lib/features/studio/ui/tooltip.ts';
	import { getSimpleEditor } from './simple-editor.svelte.ts';

	const { session } = getSimpleEditor();
	const { sync } = session;

	const status = $derived(
		describeDocumentStatus({
			status: sync.status,
			revision: session.article?.revision,
			profile: null,
			canBackUp: sync.canBackUp
		})
	);
	const Icon = $derived(status.icon);
	const interrupted = $derived(sync.status.kind === 'troubled' || sync.status.kind === 'paused');
</script>

<span
	class={['save-status', { interrupted }]}
	data-save-status={sync.status.kind}
	{@attach tooltip({ label: status.label, detail: status.detail })}
>
	<Icon class="studio-icon" aria-hidden="true" />
	<span class="label">{status.label}</span>
</span>

<style>
	.save-status {
		display: inline-flex;
		align-items: center;
		gap: var(--space-1);
		min-inline-size: 0;
		padding-inline: var(--space-1);
		color: var(--color-text-muted);
		font-size: var(--font-size-sm);
	}

	.label {
		overflow: hidden;
		text-overflow: ellipsis;
		white-space: nowrap;
	}

	.interrupted {
		color: var(--color-warning);
	}
</style>
