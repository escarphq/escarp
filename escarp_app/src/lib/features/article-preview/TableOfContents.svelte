<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { onMount } from 'svelte';

	interface ContentsEntry {
		id: string;
		title: string;
	}

	interface Props {
		entries: ContentsEntry[];
	}

	let { entries }: Props = $props();

	let activeId = $state<string>();

	onMount(() => {
		const observer = new IntersectionObserver(
			(observed) => {
				for (const entry of observed) {
					if (entry.isIntersecting) activeId = entry.target.id;
				}
			},
			{ rootMargin: '0px 0px -70% 0px' }
		);
		for (const { id } of entries) {
			const heading = document.getElementById(id);
			if (heading) observer.observe(heading);
		}
		return () => observer.disconnect();
	});
</script>

<nav class="table-of-contents" aria-labelledby="contents-heading">
	<h2 id="contents-heading">Contents</h2>
	<ol>
		{#each entries as entry (entry.id)}
			<li>
				<a
					href="#{entry.id}"
					class={{ active: entry.id === activeId }}
					aria-current={entry.id === activeId ? 'location' : undefined}
				>
					{entry.title}
				</a>
			</li>
		{/each}
	</ol>
</nav>

<style>
	.table-of-contents {
		display: grid;
		gap: var(--space-2);
		font-size: var(--font-size-sm);
	}

	h2 {
		color: var(--color-text-muted);
		font-size: var(--font-size-sm);
	}

	ol {
		display: grid;
		padding: 0;
		list-style: none;
		border-inline-start: var(--border-width-thin) solid var(--color-border);
	}

	a {
		display: block;
		margin-inline-start: calc(-1 * var(--border-width-thin));
		padding: var(--space-1) var(--space-3);
		border-inline-start: var(--border-width-thick) solid transparent;
		color: var(--color-text-muted);
		text-decoration: none;
		transition:
			color var(--duration-fast) var(--easing-standard),
			border-color var(--duration-fast) var(--easing-standard);
	}

	a:hover {
		color: var(--color-text);
	}

	a.active {
		border-inline-start-color: var(--color-brand);
		color: var(--color-text);
		font-weight: var(--font-weight-medium);
	}
</style>
