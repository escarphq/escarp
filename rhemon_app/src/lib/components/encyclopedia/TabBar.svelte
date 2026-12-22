<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import type { Snippet } from 'svelte';

	interface Tab {
		id: string;
		label: string;
		href: string;
		current?: boolean;
	}

	interface Props {
		label: string;
		tabs: readonly Tab[];
		tools?: Snippet;
	}

	let { label, tabs, tools }: Props = $props();
</script>

<div class="tab-bar">
	<nav aria-label={label}>
		<ul>
			{#each tabs as tab (tab.id)}
				<li>
					<!-- eslint-disable-next-line svelte/no-navigation-without-resolve -->
					<a href={tab.href} aria-current={tab.current ? 'page' : undefined}>{tab.label}</a>
				</li>
			{/each}
		</ul>
	</nav>
	{#if tools}<div class="tools">{@render tools()}</div>{/if}
</div>

<style>
	.tab-bar {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		justify-content: space-between;
		column-gap: var(--space-5);
		font-size: var(--font-size-sm);
	}

	ul {
		display: flex;
		flex-wrap: wrap;
		column-gap: var(--space-5);
		padding: 0;
		list-style: none;
	}

	a {
		display: flex;
		align-items: center;
		min-block-size: var(--size-control-lg);
		border-block-start: var(--size-place-marker, var(--border-width-thick)) solid transparent;
		color: var(--color-text-muted);
		text-decoration: none;
	}

	a:hover {
		color: var(--color-text);
		text-decoration: underline;
	}

	a[aria-current='page'] {
		border-block-start-color: var(--color-place);
		color: var(--color-text);
		font-weight: var(--font-weight-semibold);
		text-decoration: none;
	}

	.tools {
		--tool-end-overhang: calc(-1 * (var(--tool-padding) + var(--border-width-thin)));

		position: relative;
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		gap: var(--space-1) var(--space-4);
	}

	@media (width < 48rem) {
		ul {
			column-gap: var(--space-4);
		}

		.tools {
			margin-inline-start: var(--tool-end-overhang);
		}

		.tools > :global(a) {
			padding-inline: var(--tool-padding);
		}
	}

	@media (width < 24rem) {
		ul {
			column-gap: var(--space-3);
		}
	}

	@media (forced-colors: active) {
		a[aria-current='page'] {
			border-block-start-color: Highlight;
		}
	}
</style>
