<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { m } from '#lib/paraglide/messages.js';
	import { getLocale } from '#lib/paraglide/runtime.js';
	import FormulaMath from './FormulaMath.svelte';
	import type { RenderedFormula } from './math-tree.ts';

	interface Props {
		formula: RenderedFormula;
		alt?: string;
	}

	let { formula, alt }: Props = $props();

	let visibleWidth = $state(0);
	let contentWidth = $state(0);

	const scrollable = $derived(contentWidth > visibleWidth);
	const region = $derived(
		scrollable
			? { role: 'region', tabindex: 0, lang: getLocale(), 'aria-label': m.reader_formula() }
			: {}
	);
</script>

<div class="formula-scroller" bind:clientWidth={visibleWidth} {...region}>
	<div class="formula-content" bind:offsetWidth={contentWidth}>
		<FormulaMath {formula} {alt} />
	</div>
</div>

<style>
	.formula-scroller {
		overflow: auto hidden;
		padding-block: var(--space-1);
	}

	.formula-scroller:focus-visible {
		outline: var(--focus-ring-width) solid var(--color-focus-ring);
		outline-offset: calc(-1 * var(--focus-ring-width));
	}

	.formula-content {
		inline-size: max-content;
		min-inline-size: 100%;
	}
</style>
