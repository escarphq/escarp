<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import type { Attachment } from 'svelte/attachments';
	import { m } from '#lib/paraglide/messages.js';
	import { getLocale } from '#lib/paraglide/runtime.js';
	import FormulaMath from './FormulaMath.svelte';
	import type { RenderedFormula } from './math-tree.ts';

	interface Props {
		formula: RenderedFormula;
		alt?: string;
	}

	const OVERFLOW_TOLERANCE_PX = 1;

	let { formula, alt }: Props = $props();

	let scrollable = $state(false);

	const region = $derived(
		scrollable
			? { role: 'region', tabindex: 0, lang: getLocale(), 'aria-label': m.reader_formula() }
			: {}
	);

	const trackOverflow: Attachment<HTMLElement> = (wrapper) => {
		const observer = new ResizeObserver(() => {
			const contentWidth = wrapper.firstElementChild?.getBoundingClientRect().width ?? 0;
			scrollable = contentWidth > wrapper.getBoundingClientRect().width + OVERFLOW_TOLERANCE_PX;
		});
		observer.observe(wrapper);
		if (wrapper.firstElementChild) observer.observe(wrapper.firstElementChild);
		return () => observer.disconnect();
	};
</script>

<span class={['inline-formula', { scrollable }]} {...region} {@attach trackOverflow}>
	<FormulaMath {formula} {alt} />
</span>

<style>
	.inline-formula {
		display: inline-block;
		max-inline-size: 100%;
		overflow-x: clip;
		contain: paint;
	}

	.scrollable {
		overflow: auto hidden;
		baseline-source: last;
	}

	.scrollable:focus-visible {
		outline: var(--focus-ring-width) solid var(--color-focus-ring);
		outline-offset: calc(-1 * var(--focus-ring-width));
	}
</style>
