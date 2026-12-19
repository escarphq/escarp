<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { resolve } from '$app/paths';
	import { m } from '#lib/paraglide/messages.js';
</script>

<section class="contribute" aria-labelledby="contribute-heading">
	<h2 id="contribute-heading">{m.home_contribute_title()}</h2>
	<p>
		{m.home_contribute_text()}
		<a href={resolve('/register')}>{m.auth_create_account_link()}</a>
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
