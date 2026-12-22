<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { RHEMON_STUDIO_ENABLED } from '$app/env/public';
	import { resolve } from '$app/paths';
	import { getAccountSession } from '#lib/features/auth/account-session.svelte.ts';
	import { m } from '#lib/paraglide/messages.js';

	const session = getAccountSession();
</script>

<section class="contribute" aria-labelledby="contribute-heading">
	<h2 id="contribute-heading">{m.home_contribute_title()}</h2>
	<p>
		{m.home_contribute_text()}
		{#if session.status !== 'signed-in'}
			<a href={resolve('/register')}>{m.auth_create_account_link()}</a>
		{:else if RHEMON_STUDIO_ENABLED}
			<a href={resolve('/edit/drafts/new')}>{m.account_create_article()}</a>
		{/if}
	</p>
</section>

<style>
	.contribute {
		display: grid;
		gap: var(--space-1);
		padding-block-start: var(--space-3);
		border-block-start: var(--border-width-thin) solid var(--color-border);
	}

	h2 {
		font-size: var(--font-size-section);
	}

	p {
		max-inline-size: var(--measure-reading);
		color: var(--color-text-muted);
		font-size: var(--font-size-sm);
	}
</style>
