<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { renderCachedFormula } from '#lib/features/formulas/formula-cache.ts';
	import FormulaMath from '#lib/features/formulas/FormulaMath.svelte';

	interface Props {
		tex: string;
		alt?: string;
	}

	let { tex, alt }: Props = $props();

	const formula = $derived(renderCachedFormula(tex, 'inline').formula);
</script>

{#if formula}<FormulaMath {formula} {alt} />{:else}<code dir="ltr">{tex}</code>{/if}
