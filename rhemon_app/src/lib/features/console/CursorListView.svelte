<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts" generics="Item extends { id: string }">
	import { tick, type Snippet } from 'svelte';
	import Button from '#lib/components/ui/Button.svelte';
	import LoadFailure from '#lib/features/account-settings/LoadFailure.svelte';
	import type { ApiFailure } from '#lib/api/client.ts';
	import { describeSettingsFailure } from '#lib/features/account-settings/failures.ts';
	import { m } from '#lib/paraglide/messages.js';
	import type { CursorList } from './cursor-list.svelte.ts';

	interface Props {
		list: CursorList<Item>;
		label: string;
		failureTitle: string;
		empty: string;
		entry: Snippet<[Item]>;
		describeFailure?: (failure: ApiFailure) => string;
	}

	let {
		list,
		label,
		failureTitle,
		empty,
		entry,
		describeFailure = describeSettingsFailure
	}: Props = $props();

	let element = $state<HTMLUListElement>();

	async function loadMore() {
		const shown = list.items?.length ?? 0;
		await list.loadMore();
		await tick();
		element?.querySelector<HTMLElement>(`:scope > li:nth-child(${shown + 1})`)?.focus();
	}
</script>

<div class="cursor-list">
	{#if list.items !== null && list.items.length > 0}
		<ul bind:this={element} aria-label={label}>
			{#each list.items as item (item.id)}
				<li tabindex="-1">{@render entry(item)}</li>
			{/each}
		</ul>
	{:else if list.items !== null && !list.failure}
		<p class="note">{empty}</p>
	{/if}
	{#if list.failure}
		<LoadFailure
			title={failureTitle}
			message={describeFailure(list.failure)}
			onretry={() => void list.retry()}
		/>
	{:else if list.items === null}
		<p class="note" role="status">{m.console_list_loading()}</p>
	{:else if list.hasMore}
		<div>
			<Button pending={list.loading} onclick={() => void loadMore()}>
				{m.console_list_more()}
			</Button>
		</div>
	{/if}
</div>

<style>
	.cursor-list {
		display: grid;
		gap: var(--space-4);
	}

	.cursor-list > :global(*) {
		min-inline-size: 0;
	}

	ul {
		display: grid;
		margin: 0;
		padding: 0;
		border-block-start: var(--border-width-thin) solid var(--list-rule, var(--color-border));
		list-style: none;
	}

	li {
		min-inline-size: 0;
		padding-block: var(--list-entry-padding, var(--space-4));
	}

	li + li {
		border-block-start: var(--border-width-thin) solid var(--color-border);
	}

	.note {
		color: var(--color-text-muted);
		font-size: var(--font-size-sm);
	}
</style>
