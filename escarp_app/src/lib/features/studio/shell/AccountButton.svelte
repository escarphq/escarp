<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { resolve } from '$app/paths';
	import { getAccountSession } from '#lib/features/auth/account-session.svelte.ts';
	import { tooltip } from '../ui/tooltip.ts';

	const account = getAccountSession();

	const name = $derived(account.account?.displayName || account.account?.username || '');
	const initials = $derived(
		name
			.split(/\s+/)
			.filter(Boolean)
			.slice(0, 2)
			.map((part) => part[0]?.toUpperCase())
			.join('')
	);
</script>

{#if account.status === 'signed-in' && account.account}
	<span class="avatar" role="img" aria-label="Signed in as {name}" {@attach tooltip(name)}>
		{initials}
	</span>
{:else if account.status === 'signed-out'}
	<a class="sign-in" href={resolve('/login')} target="_blank">Sign in</a>
{:else}
	<span class="avatar placeholder" aria-hidden="true"></span>
{/if}

<style>
	.avatar {
		display: inline-grid;
		place-items: center;
		inline-size: var(--studio-control-height);
		block-size: var(--studio-control-height);
		border-radius: var(--radius-full);
		background-color: var(--studio-pressed);
		color: var(--studio-text);
		font-size: var(--studio-font-size-sm);
		font-weight: var(--font-weight-semibold);
	}

	.placeholder {
		background-color: var(--studio-raised);
	}

	.sign-in {
		padding-inline: var(--studio-gap-3);
		color: var(--studio-text-muted);
		text-decoration: none;
	}

	.sign-in:hover {
		color: var(--studio-text);
	}
</style>
