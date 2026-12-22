<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { CircleAlert, CircleCheck, Info } from '@lucide/svelte';
	import type { Snippet } from 'svelte';

	interface Props {
		title: string;
		tone?: 'info' | 'success' | 'danger';
		children?: Snippet;
	}

	let { title, tone = 'info', children }: Props = $props();

	const TONE_ICONS = { info: Info, success: CircleCheck, danger: CircleAlert };

	const Icon = $derived(TONE_ICONS[tone]);
</script>

<div class={['notice', tone]} role="note">
	<Icon class="notice-icon" aria-hidden="true" />
	<div class="notice-body">
		<p class="notice-title">{title}</p>
		{#if children}
			<div class="notice-text">{@render children()}</div>
		{/if}
	</div>
</div>

<style>
	.notice {
		display: flex;
		gap: var(--space-3);
		padding: var(--notice-padding, var(--space-3) var(--space-4));
		border: var(--border-width-thin) solid var(--notice-border, var(--color-border));
		border-block-start-color: var(--notice-rule, var(--color-border));
		border-radius: var(--radius-md);
		background-color: var(--notice-background, var(--color-surface-muted));
		font-size: var(--font-size-sm);
	}

	.danger {
		border-color: var(--notice-border, var(--color-danger));
		border-block-start-color: var(--color-danger);
	}

	.notice :global(.notice-icon) {
		flex-shrink: 0;
		inline-size: var(--size-icon);
		block-size: var(--size-icon);
		margin-block-start: calc((1lh - var(--size-icon)) / 2);
		color: var(--color-accent);
	}

	.success :global(.notice-icon) {
		color: var(--color-success);
	}

	.danger :global(.notice-icon) {
		color: var(--color-danger);
	}

	.notice-body {
		display: grid;
		gap: var(--space-1);
	}

	.notice-title {
		font-weight: var(--font-weight-semibold);
	}

	.notice-text {
		color: var(--color-text-muted);
	}
</style>
