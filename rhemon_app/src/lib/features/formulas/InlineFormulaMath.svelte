<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import FormulaMath from './FormulaMath.svelte';
	import type { RenderedFormula } from './math-tree.ts';

	interface Props {
		formula: RenderedFormula;
		alt?: string;
	}

	let { formula, alt }: Props = $props();
</script>

<span class="inline-formula"><FormulaMath {formula} {alt} /></span>

<style>
	.inline-formula {
		display: inline-block;
		max-inline-size: 100%;
		overflow-x: clip;
	}
</style>
