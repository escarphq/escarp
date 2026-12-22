<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { formatRevisionDate } from '#lib/features/articles/format.ts';
	import type { Change } from './api.ts';
	import ChangeEntry from './ChangeEntry.svelte';
	import { groupChangesByDay, repeatsPreviousArticle } from './day.ts';

	interface Props {
		changes: readonly Change[];
		showsActor?: boolean;
	}

	let { changes, showsActor = true }: Props = $props();

	const days = $derived(groupChangesByDay(changes));
</script>

<div class="change-log">
	<div class={['days', { 'with-actor': showsActor }]}>
		{#each days as day (day.day)}
			<section class="day">
				<h2>
					<time datetime={day.day}>{formatRevisionDate(day.timestamp)}</time>
				</h2>
				<ol>
					{#each day.changes as change, index (change.id)}
						{@const repeatsArticle = repeatsPreviousArticle(day.changes, index)}
						<li class={{ repeated: repeatsArticle }}>
							<ChangeEntry {change} {showsActor} {repeatsArticle} />
						</li>
					{/each}
				</ol>
			</section>
		{/each}
	</div>
</div>

<style>
	.change-log {
		container: change-log / inline-size;
		min-inline-size: 0;
	}

	.days {
		display: grid;
		grid-template-columns:
			[time] max-content [article] minmax(0, 1fr)
			[links] max-content;
		column-gap: var(--space-3);
	}

	.day,
	ol,
	li {
		display: grid;
		grid-template-columns: subgrid;
		grid-column: 1 / -1;
		min-inline-size: 0;
	}

	.day {
		padding-block-start: var(--space-2);
		border-block-start: var(--border-width-thin) solid var(--color-border);
	}

	.day:first-child {
		border-block-start-color: var(--color-rule);
	}

	.day + .day {
		margin-block-start: var(--space-5);
	}

	h2 {
		grid-column: 1 / -1;
		margin-block-end: var(--space-1);
		font-size: var(--font-size-md);
		font-weight: var(--font-weight-semibold);
	}

	ol {
		margin: 0;
		padding: 0;
		list-style: none;
	}

	li {
		padding-block: var(--space-2);
	}

	li + li {
		border-block-start: var(--border-width-thin) solid var(--color-border);
	}

	@container change-log (34rem <= width < 56rem) {
		.days {
			grid-template-columns:
				[time] max-content [article] fit-content(16rem)
				[act] minmax(0, 1fr) [links] max-content;
			column-gap: var(--space-4);
		}

		li {
			padding-block: var(--space-1);
		}
	}

	@container change-log (width >= 56rem) {
		.days {
			grid-template-columns:
				[time] max-content [article] fit-content(14rem)
				[kind] max-content [notes] minmax(0, 1fr)
				[links] max-content;
			column-gap: var(--space-4);
		}

		.with-actor {
			grid-template-columns:
				[time] max-content [article] fit-content(14rem)
				[kind] max-content [actor] fit-content(10rem)
				[notes] minmax(0, 1fr) [links] max-content;
		}

		li {
			padding-block: calc(var(--space-1) / 2);
		}

		li.repeated {
			border-block-start: none;
		}
	}
</style>
