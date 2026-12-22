<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { m } from '#lib/paraglide/messages.js';
	import { LAYOUT_CHANGES_ANCHOR, type LayoutChange } from './change-groups.ts';
	import { describeAction, describeElement } from './labels.ts';

	interface Props {
		changes: readonly LayoutChange[];
	}

	let { changes }: Props = $props();

	const total = $derived(changes.reduce((sum, { count }) => sum + count, 0));
</script>

<section aria-labelledby={LAYOUT_CHANGES_ANCHOR}>
	<h3 id={LAYOUT_CHANGES_ANCHOR}>{m.comparison_layout_title()}</h3>
	<p>{m.comparison_layout_explanation()}</p>
	<details>
		<summary>{m.comparison_layout_show({ count: total })}</summary>
		<ul>
			{#each changes as { key, change, count } (key)}
				<li>
					{describeElement(change)}
					{describeAction(change)}{count > 1 ? ` (${count}×)` : ''}
				</li>
			{/each}
		</ul>
	</details>
</section>

<style>
	section {
		display: grid;
		gap: var(--space-1);
		padding-block-start: var(--space-2);
		border-block-start: var(--border-width-thin) solid var(--color-border);
	}

	h3 {
		font-size: var(--font-size-md);
		line-height: var(--line-height-snug);
	}

	p,
	details {
		font-size: var(--font-size-sm);
	}

	p {
		color: var(--color-text-muted);
	}

	summary {
		color: var(--color-accent);
		cursor: pointer;
	}

	ul {
		display: grid;
		gap: var(--space-1);
		margin-block-start: var(--space-2);
		padding-inline-start: var(--space-4);
	}
</style>
