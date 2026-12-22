<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { m } from '#lib/paraglide/messages.js';
	import type { Change } from './api.ts';
	import {
		createSectionAnchor,
		groupChanges,
		LAYOUT_CHANGES_ANCHOR,
		SOURCE_CHANGES_ANCHOR
	} from './change-groups.ts';
	import SectionTitle from './SectionTitle.svelte';

	interface Props {
		changes: readonly Change[];
		language: string;
	}

	const MIN_TARGETS = 2;

	let { changes, language }: Props = $props();

	const groups = $derived(groupChanges(changes));
	const targetCount = $derived(
		groups.sections.length + Number(groups.sources.length > 0) + Number(groups.layout.length > 0)
	);
</script>

{#if targetCount >= MIN_TARGETS}
	<nav aria-labelledby="changed-sections">
		<h2 id="changed-sections">{m.comparison_changed_sections()}</h2>
		<ul>
			{#each groups.sections as group (group.key)}
				<li>
					<a href="#{createSectionAnchor(group)}">
						<SectionTitle section={group.section} {language} />
					</a>
				</li>
			{/each}
			{#if groups.sources.length > 0}
				<li><a href="#{SOURCE_CHANGES_ANCHOR}">{m.comparison_sources_title()}</a></li>
			{/if}
			{#if groups.layout.length > 0}
				<li><a href="#{LAYOUT_CHANGES_ANCHOR}">{m.comparison_layout_title()}</a></li>
			{/if}
		</ul>
	</nav>
{/if}

<style>
	nav {
		display: none;
	}

	h2 {
		padding-block: var(--space-2) var(--space-1);
		border-block-start: var(--border-width-thin) solid var(--color-border);
		font-size: var(--font-size-meta);
		font-weight: var(--font-weight-medium);
	}

	ul {
		padding: 0;
		list-style: none;
	}

	a {
		display: block;
		padding-block: var(--space-1);
		line-height: var(--line-height-snug);
		overflow-wrap: anywhere;
	}

	@media (width >= 67rem) {
		nav {
			display: block;
		}
	}
</style>
