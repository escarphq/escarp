<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import BadgeMark from './BadgeMark.svelte';
	import BotLabel from './BotLabel.svelte';
	import { BOT_BADGE_ID, isShownWithName, type BadgeSummary } from './types.ts';

	interface Props {
		name: string;
		badges: readonly BadgeSummary[];
	}

	let { name, badges }: Props = $props();

	const shown = $derived(badges.filter(isShownWithName));
</script>

<span class="name-with-badges">
	<span class="name">{name}</span>
	{#if shown.length > 0}
		<span class="badges">
			{#each shown as badge (badge.id)}
				{#if badge.id === BOT_BADGE_ID}
					<BotLabel />
				{:else}
					<BadgeMark {badge} />
				{/if}
			{/each}
		</span>
	{/if}
</span>

<style>
	.name-with-badges {
		display: inline-flex;
		flex-wrap: wrap;
		align-items: center;
		gap: var(--space-1) var(--space-2);
		min-inline-size: 0;
	}

	.name {
		overflow-wrap: anywhere;
	}

	.badges {
		display: inline-flex;
		align-items: center;
		gap: var(--space-1);
	}
</style>
