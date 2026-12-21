<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import type { Snippet } from 'svelte';
	import Button from '#lib/components/ui/Button.svelte';
	import Dialog from '#lib/components/ui/Dialog.svelte';
	import Notice from '#lib/components/ui/Notice.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import type { Comment } from './api.ts';
	import type { CommentFailure, CommentOutcome } from './failures.ts';

	interface Props {
		title: string;
		description: string;
		confirmLabel: string;
		run: () => Promise<CommentOutcome<Comment | null>>;
		onsuccess: (comment: Comment | null) => void;
		onclose: () => void;
		options?: Snippet;
	}

	let { title, description, confirmLabel, run, onsuccess, onclose, options }: Props = $props();

	let busy = $state(false);
	let failure = $state.raw<CommentFailure | null>(null);

	async function confirmAction(close: () => void) {
		if (busy) return;
		busy = true;
		failure = null;
		const result = await run();
		busy = false;
		if (!result.ok) {
			failure = result.failure;
			return;
		}
		onsuccess(result.value);
		close();
	}
</script>

<Dialog {title} {description} {busy} {onclose}>
	{#snippet children(close: () => void)}
		{@render options?.()}
		{#if failure}
			<div role="alert">
				<Notice tone="danger" title={m.discussion_action_failed()}>{failure.message}</Notice>
			</div>
		{/if}
		<div class="actions">
			<Button variant="primary" pending={busy} onclick={() => confirmAction(close)}>
				{confirmLabel}
			</Button>
			<Button onclick={close}>{m.discussion_cancel()}</Button>
		</div>
	{/snippet}
</Dialog>

<style>
	.actions {
		display: flex;
		flex-wrap: wrap;
		gap: var(--space-2);
	}
</style>
