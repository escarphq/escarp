<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import InlineFormulaMath from '#lib/features/formulas/InlineFormulaMath.svelte';
	import type { RenderedFormula } from '#lib/features/formulas/math-tree.ts';
	import { FormulaAllowance } from './formula-allowance.ts';
	import { FormulaPreview } from './formula-preview.svelte.ts';

	interface Props {
		tex: string;
		alt?: string;
		allowance?: FormulaAllowance;
	}

	let { tex, alt, allowance = new FormulaAllowance() }: Props = $props();

	const preview = new FormulaPreview(() => ({ tex, display: 'inline' }));
	let shown = $state.raw<RenderedFormula | undefined>();

	$effect.pre(() => {
		const formula = preview.result?.formula;
		const isAllowed = formula !== undefined && allowance.claim(formula);
		shown = isAllowed ? formula : undefined;
		return () => {
			if (isAllowed) allowance.release(formula);
		};
	});
</script>

{#if shown}<InlineFormulaMath formula={shown} {alt} />{:else}<code dir="ltr">{tex}</code>{/if}
