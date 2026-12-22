<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import Button from '#lib/components/ui/Button.svelte';
	import FormAlert from '#lib/features/auth/FormAlert.svelte';
	import { loadRemovedBody } from '#lib/features/discussions/api.ts';
	import type { CommentBlock } from '#lib/features/discussions/body.ts';
	import CommentBody from '#lib/features/discussions/CommentBody.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import { describeCommentModerationFailure } from './failures.ts';

	interface Props {
		commentId: string;
	}

	let { commentId }: Props = $props();

	const regionId = $props.id();

	let blocks = $state.raw<CommentBlock[] | null>(null);
	let failure = $state<string | null>(null);
	let loading = $state(false);

	const open = $derived(blocks !== null || failure !== null);

	async function toggle() {
		if (open) {
			blocks = null;
			failure = null;
			return;
		}
		loading = true;
		const result = await loadRemovedBody(commentId);
		loading = false;
		if (!result.ok) failure = describeCommentModerationFailure(result.failure);
		else if (result.value.length === 0) failure = m.console_comments_erased_already();
		else blocks = result.value;
	}
</script>

<div class="removed-text">
	<div>
		<Button
			variant="quiet"
			pending={loading}
			aria-expanded={open}
			aria-controls={open ? regionId : undefined}
			onclick={() => void toggle()}
		>
			{open ? m.console_comments_hide_text() : m.console_comments_show_text()}
		</Button>
	</div>
	{#if failure}
		<div id={regionId}>
			<FormAlert title={m.console_comments_text_failed()} message={failure} />
		</div>
	{:else if blocks}
		<div id={regionId} class="text" aria-label={m.console_comments_removed_text()} role="region">
			<CommentBody {blocks} />
		</div>
	{/if}
</div>

<style>
	.removed-text {
		display: grid;
		gap: var(--space-2);
	}

	.text {
		padding: var(--space-3);
		border-inline-start: var(--border-width-thick) solid var(--color-border);
		background-color: var(--color-surface-muted);
		overflow-wrap: anywhere;
	}
</style>
