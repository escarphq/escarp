<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { formatRevisionDate } from '#lib/features/articles/format.ts';
	import HistoryList from '#lib/features/articles/HistoryList.svelte';
	import type { Change } from './api.ts';
	import ChangeEntry from './ChangeEntry.svelte';
	import { groupChangesByDay } from './day.ts';

	interface Props {
		changes: readonly Change[];
		showsActor?: boolean;
	}

	let { changes, showsActor = true }: Props = $props();

	const days = $derived(groupChangesByDay(changes));
</script>

{#each days as day (day.day)}
	<section class="day">
		<h2>
			<time datetime={day.day}>{formatRevisionDate(day.timestamp)}</time>
		</h2>
		<HistoryList entries={day.changes} emptyText="">
			{#snippet entry(change: Change)}
				<ChangeEntry {change} {showsActor} />
			{/snippet}
		</HistoryList>
	</section>
{/each}

<style>
	.day {
		display: grid;
		gap: var(--space-2);
	}

	.day + .day {
		margin-block-start: var(--space-5);
	}

	h2 {
		font-size: var(--font-size-md);
		font-weight: var(--font-weight-semibold);
	}
</style>
