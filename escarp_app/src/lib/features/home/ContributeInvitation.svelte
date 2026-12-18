<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { resolve } from '$app/paths';
</script>

<section class="contribute" aria-labelledby="contribute-heading">
	<h2 id="contribute-heading">Contribute</h2>
	<p>
		Escarp has no notability threshold. If a subject can be documented with sources, it belongs
		here, and every change stays visible in its revision history.
		<a href={resolve('/register')}>Create an account</a>
	</p>
</section>

<style>
	.contribute {
		display: grid;
		gap: var(--space-2);
		padding-block-start: var(--space-4);
		border-block-start: var(--border-width-thin) solid var(--color-border);
	}

	h2 {
		font-size: var(--font-size-md);
	}

	p {
		max-inline-size: var(--measure-reading);
		color: var(--color-text-muted);
		font-size: var(--font-size-sm);
	}
</style>
