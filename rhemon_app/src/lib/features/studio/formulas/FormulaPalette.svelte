<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { m } from '#lib/paraglide/messages.js';
	import { tooltip } from '../ui/tooltip.ts';
	import InlineFormula from './InlineFormula.svelte';
	import { SNIPPET_GROUPS } from './snippets.ts';

	interface Props {
		oninsert: (template: string) => void;
	}

	let { oninsert }: Props = $props();

	let activeId = $state(SNIPPET_GROUPS[0].id);

	const active = $derived(SNIPPET_GROUPS.find(({ id }) => id === activeId) ?? SNIPPET_GROUPS[0]);

	function keepSourceFocused(event: MouseEvent) {
		event.preventDefault();
	}
</script>

<div class="palette" role="group" aria-label={m.studio_formula_palette()}>
	<div class="groups">
		{#each SNIPPET_GROUPS as group (group.id)}
			<button
				type="button"
				class="group"
				aria-label={group.label}
				aria-pressed={group.id === active.id}
				{@attach tooltip({ label: group.label })}
				onmousedown={keepSourceFocused}
				onclick={() => (activeId = group.id)}
			>
				{group.symbol}
			</button>
		{/each}
	</div>
	<div class="snippets" role="group" aria-label={active.label}>
		{#each active.snippets as snippet (snippet.template)}
			<button
				type="button"
				class="snippet"
				aria-label={snippet.label}
				{@attach tooltip({ label: snippet.label })}
				onmousedown={keepSourceFocused}
				onclick={() => oninsert(snippet.template)}
			>
				<span aria-hidden="true"><InlineFormula tex={snippet.preview} /></span>
			</button>
		{/each}
	</div>
</div>

<style>
	.palette {
		display: grid;
		gap: var(--studio-gap-2);
	}

	.groups {
		display: flex;
		gap: 1px;
		padding: 1px;
		border-radius: var(--studio-radius);
		background-color: var(--studio-field);
	}

	.group {
		flex: 1;
		min-inline-size: 0;
		block-size: var(--studio-control-height-sm);
		border-radius: var(--studio-radius);
		color: var(--studio-text-subtle);
		font-size: var(--studio-font-size);
		line-height: 1;
	}

	.group:hover {
		color: var(--studio-text);
	}

	.group[aria-pressed='true'] {
		background-color: var(--studio-pressed);
		color: var(--studio-text);
	}

	.snippets {
		display: grid;
		grid-template-columns: repeat(auto-fill, minmax(var(--studio-panel-header-height), 1fr));
		gap: 1px;
		max-block-size: calc(var(--studio-panel-header-height) * 4);
		overflow-y: auto;
		scrollbar-width: thin;
	}

	.snippet {
		display: grid;
		place-items: center;
		overflow: hidden;
		min-inline-size: 0;
		block-size: var(--studio-panel-header-height);
		border-radius: var(--studio-radius);
		color: var(--studio-text);
		font-size: var(--studio-font-size-title);
	}

	.snippet:hover {
		background-color: var(--studio-hover);
	}

	.group:focus-visible,
	.snippet:focus-visible {
		outline-offset: calc(-1 * var(--border-width-thick));
	}
</style>
